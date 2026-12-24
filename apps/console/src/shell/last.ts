import { viewingAs } from "~/auth/view-as";
import { readStoredJson, writeStored } from "~/storage";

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
