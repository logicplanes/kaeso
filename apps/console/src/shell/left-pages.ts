import { useEffect } from "react";
import { useQuery } from "@tanstack/react-query";
import { projectRightsQuery, useOrgRights, useSession } from "~/auth/session";
import { readStoredJson, writeStored } from "~/storage";
import type { LeftPages } from "./app-sidebar";
import { AREAS_KEY, placeOf } from "./areas";
import { ORG_AREA_PAGES, PROJECT_PAGES, mayOpen, orgPath, projectPath } from "./pages";
import { FIRST_SETTINGS, lastSettings, settingsPageAt, useSettingsGroups, type SettingsGroup } from "./settings-groups";

// Names of the console's own pages, a project's behind its id, never addresses: an organization's two areas under its id, the
// settings once for all of them. What the browser hands back may be anything, so it only counts where it names a page that
// exists and that the person may open today.
type Stored = Record<string, Partial<Record<"home" | "project", unknown>> | string | null> | null;

const stored = () => readStoredJson(AREAS_KEY) as Stored;
const storedOf = (org: string) => {
  const own = stored()?.[org];
  return own && typeof own === "object" ? own : undefined;
};

function leave(org: string | undefined, project: string | undefined, groups: SettingsGroup[], pathname: string): void {
  const at = placeOf(pathname);
  const [, , , second = "", , fifth = ""] = pathname.split("/");
  const keep = (next: NonNullable<Stored>) => writeStored(AREAS_KEY, JSON.stringify({ ...stored(), ...next }));
  if (at.area === "settings") {
    const page = settingsPageAt(groups, pathname);
    if (page) keep({ settings: page });
  } else if (org && at.area === "project") {
    // Of a project that is gone nothing is kept.
    if (at.project === project && PROJECT_PAGES.some((p) => p.path === fifth)) keep({ [org]: { ...storedOf(org), project: `${at.project}/${fifth}` } });
  } else if (org && at.org && ORG_AREA_PAGES.some((p) => p.path === second)) keep({ [org]: { ...storedOf(org), home: second } });
}

/** Keeps the page as the last one of its area, and says where each area was left, for the pages that may still be opened. */
export function useLeftPages(org: string | undefined, project: string | undefined, pathname: string, onLeft: (left: LeftPages) => void): void {
  const session = useSession();
  const rights = useOrgRights(org ?? "");
  const groups = useSettingsGroups(org);
  // Read, never asked for: until they are known, the page itself says when it may no longer be opened.
  const may = useQuery({ ...projectRightsQuery(session, org ?? "", project ?? ""), enabled: false }).data?.rights;
  useEffect(() => {
    leave(org, project, groups, pathname);
    const own = org ? storedOf(org) : undefined;
    const home = ORG_AREA_PAGES.find((p) => p.path === own?.home && rights.has(p.right));
    const page = PROJECT_PAGES.find((p) => `${project}/${p.path}` === own?.project && (!may || mayOpen(p, may)));
    const settings = lastSettings(groups, pathname);
    onLeft({
      ...(org && home?.path ? { home: `${orgPath(org)}/${home.path}` } : {}),
      ...(org && project && page?.path ? { project: `${projectPath(org, project)}/${page.path}` } : {}),
      ...(settings !== FIRST_SETTINGS ? { settings } : {}),
    });
  }, [org, project, pathname, rights, may, groups, onLeft]);
}
