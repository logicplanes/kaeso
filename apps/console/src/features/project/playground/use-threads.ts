import { useCallback, useEffect, useRef, useState } from "react";
import { isApiError } from "~/api/errors";
import { streamPlayground, type PlaygroundRequest } from "~/api/playground";
import { locale, t } from "~/i18n";
import { useUnmount } from "~/shell/tabs/page-hooks";
import { applyEvent, endResponse, isLive, newResponse, type Mode, type ResponseState, type Turn } from "./responses";
import type { DecisionQuestion } from "@logicplanes/kaeso-ui/playground";
import type { TurnFile } from "./attachments";
import type { MediaRun } from "./media";

async function inLanguage(message: string): Promise<string> {
  if (locale() === "en") return message;
  try {
    return (await import("~/api/gateway-errors")).translateMessage(message);
  } catch {
    return message;
  }
}

export interface Thread {
  key: string;
  turns: Turn[];
}

let next = 0;
const id = (prefix: string) => `${prefix}${++next}`;
const newThread = (): Thread => ({ key: id("col"), turns: [] });

/** What a column sends: a chat request, or a media run of the model's mode with the questions a decision asks. */
export type Sent = { mode: Mode; files: TurnFile[]; questions?: DecisionQuestion[] | undefined } & (
  { request: PlaygroundRequest; media?: undefined } | { media: MediaRun; request?: undefined }
);
export type Send = Sent & { column: number };

// Audio a turn made plays from a blob: link that holds its bytes until it is revoked.
function release(turns: readonly Turn[]) {
  for (const turn of turns) for (const item of turn.response.media ?? []) if (item.src.startsWith("blob:")) URL.revokeObjectURL(item.src);
}

const settled = (threads: Thread[], now: number): Thread[] =>
  threads.map((t) => ({ ...t, turns: t.turns.map((x) => (isLive(x.response) ? { ...x, response: endResponse(x.response, "stopped", now) } : x)) }));

export function useThreads(
  org: string,
  project: string,
  columns: number,
  { initial, onLeave }: { initial?: Thread[] | undefined; onLeave?: ((threads: Thread[]) => void) | undefined } = {},
) {
  const [threads, setThreads] = useState<Thread[]>(() => (initial?.length === columns ? initial : Array.from({ length: columns }, newThread)));
  if (threads.length !== columns) {
    setThreads(threads.length > columns ? threads.slice(0, columns) : [...threads, ...Array.from({ length: columns - threads.length }, newThread)]);
  }

  const controllers = useRef(new Map<string, AbortController>());
  const finished = useRef(new Set<string>());
  const live = useRef(new Map<string, ResponseState>());
  const frame = useRef<number | null>(null);
  const mounted = useRef(true);
  const latest = useRef(threads);
  const leave = useRef(onLeave);
  const cleared = useRef<Turn[]>([]);
  // The turns the last prompt made, one per column, which Edit takes back.
  const [lastSend, setLastSend] = useState<readonly string[]>([]);
  useEffect(() => {
    latest.current = threads;
    leave.current = onLeave;
  });

  const flush = useCallback(() => {
    if (frame.current !== null) cancelAnimationFrame(frame.current);
    frame.current = null;
    const snapshot = new Map(live.current);
    for (const [turn, r] of snapshot) if (!isLive(r)) live.current.delete(turn);
    setThreads((ts) =>
      ts.map((t) =>
        t.turns.some((x) => snapshot.has(x.id))
          ? { ...t, turns: t.turns.map((x) => (snapshot.has(x.id) ? { ...x, response: snapshot.get(x.id) as ResponseState } : x)) }
          : t,
      ),
    );
  }, []);
  const schedule = useCallback(() => {
    if (frame.current === null) frame.current = requestAnimationFrame(flush);
  }, [flush]);

  useEffect(() => {
    mounted.current = true;
  }, []);
  // A window's tab behind another keeps its page, and the answers stream on; they stop once the page is gone.
  useUnmount(() => {
    mounted.current = false;
    leave.current?.(settled(latest.current, performance.now()));
    release(cleared.current);
    for (const c of controllers.current.values()) c.abort();
    controllers.current.clear();
    if (frame.current !== null) cancelAnimationFrame(frame.current);
  });

  const settle = useCallback(
    async (turn: Turn, state: ResponseState) => {
      const settled = state.status === "failed" && state.error ? { ...state, error: await inLanguage(state.error) } : state;
      live.current.set(turn.id, settled);
      if (mounted.current) flush();
    },
    [flush],
  );

  const run = useCallback(
    async (turn: Turn, request: PlaygroundRequest) => {
      const controller = new AbortController();
      controllers.current.set(turn.id, controller);
      let state = turn.response;
      let settled = false;
      // The gateway logs the reply under the id it answers with, whatever the reply turns out to be.
      const answered = (answer: Response) => {
        const id = answer.headers.get("kaeso-request-id");
        if (id) state = { ...state, requestId: id };
      };
      try {
        for await (const event of streamPlayground(org, project, request, controller.signal, answered)) {
          let data: Record<string, unknown>;
          try {
            data = JSON.parse(event.data) as Record<string, unknown>;
          } catch {
            continue;
          }
          if (!data || typeof data !== "object") continue;
          const next = applyEvent(state, event.event, data, performance.now());
          if (next === state) continue;
          state = next;
          if (isLive(state)) {
            live.current.set(turn.id, state);
            schedule();
            continue;
          }
          settled = true;
          finished.current.add(turn.id);
          void settle(turn, state);
        }
        if (isLive(state))
          state = controller.signal.aborted
            ? endResponse(state, "stopped", performance.now())
            : endResponse(state, "failed", performance.now(), t("playground.streamEnded", "The stream ended before the model finished. Try again."));
      } catch (e) {
        if (controller.signal.aborted) state = endResponse(state, "stopped", performance.now());
        else
          state = endResponse(
            state,
            "failed",
            performance.now(),
            isApiError(e) ? e.message : t("playground.connectionClosed", "The connection closed before the reply finished. Try again."),
            isApiError(e) ? e.requestId : null,
          );
      } finally {
        controllers.current.delete(turn.id);
        finished.current.delete(turn.id);
      }
      if (!settled) await settle(turn, state);
    },
    [org, project, schedule, settle],
  );

  const runMedia = useCallback(
    async (turn: Turn, media: MediaRun) => {
      const controller = new AbortController();
      controllers.current.set(turn.id, controller);
      const report = (state: ResponseState) => {
        live.current.set(turn.id, state);
        schedule();
      };
      let state: ResponseState;
      try {
        state = await media(controller.signal, report, { ...turn.response, status: "streaming" });
      } catch (e) {
        const now = performance.now();
        state = controller.signal.aborted
          ? endResponse(turn.response, "stopped", now)
          : endResponse(
              turn.response,
              "failed",
              now,
              isApiError(e) ? e.message : t("playground.connectionClosed", "The connection closed before the reply finished. Try again."),
              isApiError(e) ? e.requestId : null,
            );
      } finally {
        controllers.current.delete(turn.id);
      }
      await settle(turn, state);
    },
    [schedule, settle],
  );

  const start = useCallback(
    (turn: Turn, s: Sent) => {
      if (s.media) void runMedia(turn, s.media);
      else void run(turn, s.request);
    },
    [run, runMedia],
  );

  const send = useCallback(
    (prompt: string, sends: Send[]) => {
      const now = performance.now();
      const turns = sends.map((s) => ({
        ...s,
        turn: {
          id: id("turn"),
          mode: s.mode,
          prompt,
          ...(s.files.length ? { files: s.files } : {}),
          ...(s.questions ? { questions: s.questions } : {}),
          response: newResponse(now),
        } satisfies Turn,
      }));
      for (const t of turns) live.current.set(t.turn.id, t.turn.response);
      release(cleared.current);
      cleared.current = [];
      setLastSend(turns.map((t) => t.turn.id));
      setThreads((ts) => ts.map((t, i) => ({ ...t, turns: [...t.turns, ...turns.filter((x) => x.column === i).map((x) => x.turn)] })));
      for (const t of turns) start(t.turn, t);
    },
    [start],
  );

  const retry = useCallback(
    (column: number, again: Sent) => {
      const thread = threads[column];
      const last = thread?.turns.at(-1);
      if (!thread || !last || isLive(last.response)) return;
      const turn: Turn = {
        id: id("turn"),
        mode: again.mode,
        prompt: last.prompt,
        ...(again.files.length ? { files: again.files } : {}),
        ...(again.questions ? { questions: again.questions } : {}),
        response: newResponse(performance.now()),
      };
      live.current.set(turn.id, turn.response);
      setLastSend((ids) => ids.map((x) => (x === last.id ? turn.id : x)));
      release([last]);
      setThreads((ts) => ts.map((t) => (t.key === thread.key ? { ...t, turns: [...t.turns.slice(0, -1), turn] } : t)));
      start(turn, again);
    },
    [threads, start],
  );

  const stop = useCallback(() => {
    for (const [turn, c] of controllers.current) if (!finished.current.has(turn)) c.abort();
  }, []);

  const cancel = useCallback((turn: string) => controllers.current.get(turn)?.abort(), []);

  const add = useCallback(() => setThreads((ts) => [...ts, newThread()]), []);

  const remove = (column: number) => {
    threads[column]?.turns.forEach((x) => controllers.current.get(x.id)?.abort());
    release(threads.filter((_, i) => i === column).flatMap((t) => t.turns));
    setThreads((ts) => ts.filter((_, i) => i !== column));
  };

  const clear = (): Thread[] => {
    stop();
    const before = settled(threads, performance.now());
    release(cleared.current);
    cleared.current = before.flatMap((t) => t.turns);
    setLastSend([]);
    setThreads((ts) => ts.map((t) => ({ ...t, turns: [] })));
    return before;
  };

  // Edit: the last prompt's turns leave every column, kept until the next send or clear so
  // Undo can put them back.
  const takeLast = (): Thread[] => {
    const taken = new Set(lastSend);
    const before = settled(threads, performance.now());
    release(cleared.current);
    cleared.current = before.flatMap((t) => t.turns.filter((x) => taken.has(x.id)));
    setLastSend([]);
    setThreads((ts) =>
      ts.map((t) => {
        const last = t.turns.at(-1);
        return last && taken.has(last.id) ? { ...t, turns: t.turns.slice(0, -1) } : t;
      }),
    );
    return before;
  };

  const putBack = (before: Thread[]) => {
    setLastSend(cleared.current.map((x) => x.id));
    cleared.current = [];
    setThreads((ts) =>
      ts.map((t) => {
        const kept = before.find((b) => b.key === t.key);
        return kept && kept.turns.length === t.turns.length + 1 ? kept : t;
      }),
    );
  };

  const restore = (before: Thread[]) => {
    cleared.current = [];
    setThreads((ts) =>
      ts.map((t) => {
        const kept = before.find((b) => b.key === t.key);
        return kept && t.turns.length === 0 ? kept : t;
      }),
    );
  };

  const busy = threads.some((t) => t.turns.some((x) => isLive(x.response)));
  // The last prompt's turns, which Edit takes back once no reply is arriving.
  const editable: ReadonlySet<string> = new Set(busy ? [] : lastSend);
  return { threads, busy, editable, send, retry, stop, cancel, add, remove, clear, restore, takeLast, putBack };
}
