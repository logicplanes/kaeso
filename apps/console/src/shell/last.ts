import { viewingAs } from "~/auth/view-as";
import { readStoredJson, writeStored } from "~/storage";
import { AREAS_KEY } from "./areas";

export const LAST_PLACE_KEY = "kaeso:last";
export const PROJECT_ROWS_KEY = "kaeso:sidebar-projects";
export const RECENT_PROJECTS_KEY = "kaeso:recent-projects";
const RECENT_PROJECTS = 20;

export interface LastPlace {
  org: string;
  project?: string;
}

export function readLast(): LastPlace | null {
  const value = readStoredJson(LAST_PLACE_KEY) as Partial<LastPlace> | null;
  if (typeof value?.org !== "string" || !value.org) return null;
  return typeof value.project === "string" && value.project ? { org: value.org, project: value.project } : { org: value.org };
}

/** The project last used in an organization, also once one of the organization's own pages is the last place. */
export function lastProject(org: string | undefined): string | undefined {
  if (!org) return undefined;
  const last = readLast();
  if (last?.org === org && last.project) return last.project;
  const left = (readStoredJson(AREAS_KEY) as Record<string, { project?: unknown } | null> | null)?.[org]?.project;
  return typeof left === "string" ? left.split("/")[0] || undefined : undefined;
}

export function writeLast(place: LastPlace): void {
  writeStored(LAST_PLACE_KEY, JSON.stringify(place));
  if (place.project && !viewingAs())
    writeStored(RECENT_PROJECTS_KEY, JSON.stringify([place.project, ...readRecentProjects().filter((id) => id !== place.project)].slice(0, RECENT_PROJECTS)));
}

/** The projects opened last in this browser, in any organization, the newest first. */
export function readRecentProjects(): string[] {
  const ids = readStoredJson(RECENT_PROJECTS_KEY);
  return Array.isArray(ids) ? ids.filter((id): id is string => typeof id === "string") : [];
}
