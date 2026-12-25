import { useEffect, useSyncExternalStore } from "react";
import type { IconData } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { readStored, readStoredJson, writeStored } from "~/storage";

export interface RecentEntity {
  kind: "key" | "model" | "member" | "service-account" | "request";
  id: string;
  label: string;
  href: string;
  detail?: string | undefined;
  /** Kept at the top until the person unpins it. */
  pinned?: boolean | undefined;
}

export const RECENT_KEY = "kaeso:recent";
const MAX = 8;

export function readRecent(): RecentEntity[] {
  const v = readStoredJson(RECENT_KEY);
  return Array.isArray(v) ? (v as RecentEntity[]).filter((e) => e && typeof e.href === "string" && typeof e.label === "string") : [];
}

const same = (a: RecentEntity, b: RecentEntity) => a.kind === b.kind && a.id === b.id;
const listeners = new Set<() => void>();
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};
const stored = () => readStored(RECENT_KEY);

function store(entities: RecentEntity[]): void {
  writeStored(RECENT_KEY, JSON.stringify(entities));
  for (const l of listeners) l();
}

/** What was opened last, the pinned ones first, then newest first, and again whenever this window opens something. */
export function useRecent(): RecentEntity[] {
  useSyncExternalStore(subscribe, stored);
  return readRecent();
}

export function rememberRecent(entity: RecentEntity): void {
  const known = readRecent();
  const before = known.find((e) => same(e, entity));
  // A pinned one keeps its place among the pinned.
  if (before?.pinned) store(known.map((e) => (e === before ? { ...entity, pinned: true } : e)));
  else store([...known.filter((e) => e.pinned), entity, ...known.filter((e) => !e.pinned && e !== before).slice(0, MAX - 1)]);
}

export function pinRecent(entity: RecentEntity, pinned: boolean): void {
  const rest = readRecent().filter((e) => !same(e, entity));
  store([...rest.filter((e) => e.pinned), { ...entity, pinned }, ...rest.filter((e) => !e.pinned)]);
}

export function forgetRecent(entity: RecentEntity): void {
  store(readRecent().filter((e) => !same(e, entity)));
}

export function recentHint(kind: RecentEntity["kind"]): string {
  switch (kind) {
    case "key":
      return t("shell.kind.key", "Key");
    case "model":
      return t("common.model", "Model");
    case "member":
      return t("shell.kind.member", "Member");
    case "service-account":
      return t("shell.kind.serviceAccount", "Service account");
    case "request":
      return t("shell.kind.request", "Request");
  }
}

export type RecentIcons = Record<RecentEntity["kind"], IconData>;

export function useRememberRecent(entity: RecentEntity | null): void {
  const kind = entity?.kind;
  const id = entity?.id;
  const label = entity?.label;
  const href = entity?.href;
  const detail = entity?.detail;
  useEffect(() => {
    if (kind && id && label && href) rememberRecent({ kind, id, label, href, ...(detail ? { detail } : {}) });
  }, [kind, id, label, href, detail]);
}
