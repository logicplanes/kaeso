import { useCallback, useEffect, useRef, useState } from "react";
import { isApiError } from "~/api/errors";
import { loadGatewayErrors } from "~/api/gateway-rules";
import type { RouteStep, RouteUnclassified } from "~/api/generated/types";
import { streamPlayground, type PlaygroundRequest } from "~/api/playground";
import { t } from "~/i18n";
import { applyEvent, endResponse, isLive, newResponse, type ResponseState } from "../../playground/responses";
import { walk, type DraftBest, type DraftClassify, type DraftCondition, type DraftSplit, type DraftStep } from "./draft";

export type Walked = { path: string; model: string | null; status: number | null; ms: number | null };
/** A classify step's answer: the label it gave, or `else` and why. */
export type Labelled = {
  path: string;
  model: string | null;
  label: string;
  percent: number | null;
  cached: boolean;
  why: RouteUnclassified | null;
  ms: number | null;
};

export const ROUTE_HEADER = "kaeso-route";

function sfString(text: string, at: number): { value: string; end: number } | null {
  if (text[at] !== '"') return null;
  let value = "";
  for (let i = at + 1; i < text.length; i++) {
    const c = text[i];
    if (c === "\\") {
      value += text[i + 1] ?? "";
      i++;
    } else if (c === '"') return { value, end: i + 1 };
    else value += c;
  }
  return null;
}

type Entry = { path: string; params: Map<string, string | true> };

function entries(header: string): Entry[] {
  const out: Entry[] = [];
  let i = 0;
  while (i < header.length) {
    while (header[i] === " " || header[i] === ",") i++;
    const path = sfString(header, i);
    if (!path) break;
    i = path.end;
    const params = new Map<string, string | true>();
    while (header[i] === ";") {
      const key = /^[a-z*][a-z0-9_.*-]*/.exec(header.slice(i + 1))?.[0] ?? "";
      i += 1 + key.length;
      if (header[i] !== "=") {
        params.set(key, true);
        continue;
      }
      i++;
      const quoted = sfString(header, i);
      if (quoted) {
        i = quoted.end;
        params.set(key, quoted.value);
        continue;
      }
      const bare = header.slice(i).replace(/[;,\s][\s\S]*$/, "");
      i += bare.length;
      params.set(key, bare);
    }
    out.push({ path: path.value, params });
  }
  return out;
}

const text = (v: string | true | undefined) => (typeof v === "string" ? v : null);
const number = (v: string | true | undefined) => (typeof v === "string" && v !== "" && Number.isFinite(Number(v)) ? Number(v) : null);

export function parseRoute(header: string | null): Walked[] {
  if (!header) return [];
  return entries(header)
    .filter((e) => !e.params.has("by") && !e.params.has("classify"))
    .map((e) => ({ path: e.path, model: text(e.params.get("model")), status: number(e.params.get("status")), ms: number(e.params.get("dur")) }));
}

const UNCLASSIFIED: readonly RouteUnclassified[] = [
  "unsure",
  "refused",
  "timeout",
  "failed",
  "limited",
  "held",
  "skipped",
  "no_text",
  "token_count",
  "removed",
];

export function parseLabels(header: string | null): Labelled[] {
  if (!header) return [];
  return entries(header)
    .filter((e) => e.params.has("classify"))
    .map((e) => {
      const why = text(e.params.get("else"));
      return {
        path: e.path,
        model: text(e.params.get("model")),
        label: text(e.params.get("label")) ?? "else",
        percent: number(e.params.get("p")),
        cached: e.params.get("cached") === true,
        why: UNCLASSIFIED.find((u) => u === why) ?? null,
        ms: number(e.params.get("dur")),
      };
    });
}

export type Tone = "success" | "warning" | "danger";
export const toneOf = (status: number): Tone => (status >= 500 || status < 200 ? "danger" : status >= 400 ? "warning" : "success");

export type Passed =
  | { kind: "decision"; step: DraftCondition | DraftSplit | DraftBest | DraftClassify; path: string; taken: string }
  | { kind: "tried"; step: DraftStep; path: string; walked: Walked; last: boolean };

export function passed(root: DraftStep, walked: readonly Walked[]): Passed[] {
  const byPath = new Map([...walk(root)].map(({ step, path }) => [path, step]));
  const listed = new Set<string>();
  const out: Passed[] = [];
  walked.forEach((w, index) => {
    const parts = w.path.split(".");
    for (let end = 1; end < parts.length; end++) {
      const path = parts.slice(0, end).join(".");
      const step = byPath.get(path);
      if (!step || step.type === "model" || listed.has(path)) continue;
      listed.add(path);
      out.push({ kind: "decision", step, path, taken: parts.slice(end).join(".") });
    }
    const step = byPath.get(w.path);
    if (step) out.push({ kind: "tried", step, path: w.path, walked: w, last: index === walked.length - 1 });
  });
  return out;
}

export function pathIds(root: DraftStep, walked: readonly Walked[]): string[] {
  return passed(root, walked).map((p) => p.step.id);
}

export type Sent = {
  prompt: string;
  route: RouteStep;
  headers: { name: string; value: string }[];
  response: ResponseState;
  walked: Walked[] | null;
  labels: Labelled[];
  status: number | null;
  requestId: string | null;
};

// As the gateway wrote it when the texts can't be fetched.
const inWords = (message: string): Promise<string> =>
  loadGatewayErrors().then(
    (errors) => errors.translateMessage(message),
    () => message,
  );

export function useRouteSend(org: string, project: string) {
  const [sent, setSent] = useState<Sent | null>(null);
  const controller = useRef<AbortController | null>(null);
  const live = useRef<Sent | null>(null);
  const frame = useRef(0);

  // requestAnimationFrame ids start at 1, so 0 is none and cancelling it does nothing.
  const flush = useCallback(() => {
    cancelAnimationFrame(frame.current);
    frame.current = 0;
    setSent(live.current);
  }, []);

  useEffect(
    () => () => {
      controller.current?.abort();
      cancelAnimationFrame(frame.current);
    },
    [],
  );

  const send = useCallback(
    async (prompt: string, request: PlaygroundRequest & { route: RouteStep }) => {
      controller.current?.abort();
      const abort = new AbortController();
      controller.current = abort;
      let current: Sent = {
        prompt,
        route: request.route,
        headers: request.headers ?? [],
        response: newResponse(performance.now()),
        walked: null,
        labels: [],
        status: null,
        requestId: null,
      };
      const publish = (change: (s: Sent) => Sent, now: boolean) => {
        current = change(current);
        live.current = current;
        if (now) flush();
        else if (!frame.current) frame.current = requestAnimationFrame(flush);
      };
      publish((s) => s, true);
      const answered = (answer: Response) =>
        publish((s) => {
          const header = answer.headers.get(ROUTE_HEADER);
          return { ...s, walked: parseRoute(header), labels: parseLabels(header), status: answer.status, requestId: answer.headers.get("kaeso-request-id") };
        }, true);
      let failure: unknown = null;
      try {
        for await (const event of streamPlayground(org, project, request, abort.signal, answered)) {
          let data: unknown;
          try {
            data = JSON.parse(event.data);
          } catch {
            continue;
          }
          if (!data || typeof data !== "object") continue;
          const state = current.response;
          const next = applyEvent(state, event.event, data as Record<string, unknown>, performance.now());
          if (next !== state) publish((s) => ({ ...s, response: next }), !isLive(next));
        }
      } catch (e) {
        failure = e;
      }
      const state = current.response;
      if (!isLive(state)) return;
      const now = performance.now();
      const refused = isApiError(failure) ? await inWords(failure.message) : null;
      // Another request may have been sent meanwhile.
      if (controller.current !== abort) return;
      const ended = abort.signal.aborted
        ? endResponse(state, "stopped", now)
        : failure === null
          ? endResponse(state, "failed", now, t("playground.streamEnded", "The stream ended before the model finished. Try again."))
          : endResponse(state, "failed", now, refused ?? t("playground.connectionClosed", "The connection closed before the reply finished. Try again."));
      publish((s) => ({ ...s, response: ended }), true);
    },
    [org, project, flush],
  );

  const stop = useCallback(() => controller.current?.abort(), []);

  return { sent, send, stop, busy: !!sent && isLive(sent.response) };
}
