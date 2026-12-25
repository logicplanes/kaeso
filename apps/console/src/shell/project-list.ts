import { useEffect } from "react";
import type { ProjectView } from "~/api/generated/types";
import { useViewAs } from "~/auth/view-as";
import { compareNames } from "~/format/collate";
import { readStored, writeStored } from "~/storage";
import { PROJECT_ROWS_KEY, readRecentProjects } from "./last";

const place = (ids: readonly string[], id: string) => (ids.includes(id) ? ids.indexOf(id) : ids.length);

/** Every project: the pinned ones first, then by last use, then by name. */
export const byUse = (all: readonly ProjectView[], pinned: readonly string[], recent: readonly string[]): ProjectView[] =>
  [...all].sort((a, b) => place(pinned, a.id) - place(pinned, b.id) || place(recent, a.id) - place(recent, b.id) || compareNames(a.name, b.name));

/**
 * The projects a menu lists: up to `atMost` all of them as they are, the pinned ones first; of more only the pinned and the
 * last used ones, five in all, so that what stands under them stays in sight.
 */
export function shownProjects(all: readonly ProjectView[], pinned: readonly string[], recent: readonly string[], atMost: number): ProjectView[] {
  if (all.length > atMost) return byUse(all, pinned, recent).slice(0, Math.max(5, pinned.filter((id) => all.some((p) => p.id === id)).length));
  return [...all].sort((a, b) => place(pinned, a.id) - place(pinned, b.id));
}

/** The projects opened last, the newest first; none while the console is seen as somebody else, whose they are not. */
export function useRecentProjects(): readonly string[] {
  return useViewAs() ? [] : readRecentProjects();
}

/** More projects than this, and the sidebar lists only some of them. */
export const PROJECTS_AT_MOST = 20;

/** The rows the projects took last time: held while they load, or what stands under them jumps. */
export function lastProjectRows(): number {
  const rows = Number(readStored(PROJECT_ROWS_KEY) ?? Number.NaN);
  return Number.isInteger(rows) && rows >= 0 && rows <= PROJECTS_AT_MOST ? rows : 2;
}

/** Keeps how many rows the projects take, once they are known, but not those of a preview. */
export function useKeptProjectRows(rows: number | undefined): void {
  const viewAs = !!useViewAs();
  useEffect(() => {
    if (rows !== undefined && !viewAs) writeStored(PROJECT_ROWS_KEY, String(rows));
  }, [rows, viewAs]);
}
