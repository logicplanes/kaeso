import { useEffect } from "react";
import { useQuery } from "@tanstack/react-query";
import { projectRightsQuery, useOrgRights, useSession } from "~/auth/session";
import { readStoredJson, writeStored } from "~/storage";
import type { LeftPages } from "./app-sidebar";
import { AREAS_KEY, placeOf } from "./areas";
import { ORG_AREA_PAGES, PROJECT_PAGES, orgPath, projectPath } from "./pages";
import { INSTANCE_PAGES, ORG_SETTINGS_PAGES } from "./settings-pages";

const INSTANCE = "instance/";

// Names of the console's own pages, a project's behind its id, never addresses. What the browser hands back may be anything, so it only counts where it
// names a page that exists and that the person may open today.
type Stored = Record<string, Partial<Record<"home" | "project" | "settings", unknown>> | null> | null;

const stored = () => readStoredJson(AREAS_KEY) as Stored;

function pageOf(pathname: string): { area: "home" | "project" | "settings"; page: string } | undefined {
  const { area, org, project } = placeOf(pathname);
  const [, , first, second = "", third = "", fifth = ""] = pathname.split("/");
  if (area === "home" && org && ORG_AREA_PAGES.some((p) => p.path === second)) return { area, page: second };
  if (area === "project" && PROJECT_PAGES.some((p) => p.path === fifth)) return { area, page: `${project}/${fifth}` };
  if (area !== "settings") return undefined;
  if (first === "instance") return INSTANCE_PAGES.some((p) => p.path === second) ? { area, page: INSTANCE + second } : undefined;
  return ORG_SETTINGS_PAGES.some((p) => p.path === third) ? { area, page: third } : undefined;
}

function leave(org: string, pathname: string): void {
  const at = pageOf(pathname);
  if (!at) return;
  const next = { ...stored()?.[org], [at.area]: at.page };
  writeStored(AREAS_KEY, JSON.stringify({ ...stored(), [org]: next }));
}

/** Keeps the page as the last one of its area, and says where each area was left, for the pages that may still be opened. */
export function useLeftPages(org: string, project: string | undefined, pathname: string, onLeft: (left: LeftPages) => void): void {
  const session = useSession();
  const rights = useOrgRights(org);
  // Read, never asked for: until they are known, the page itself says when it may no longer be opened.
  const may = useQuery({ ...projectRightsQuery(session, org, project ?? ""), enabled: false }).data?.rights;
  const admin = session.user.is_instance_admin;
  useEffect(() => {
    leave(org, pathname);
    const own = stored()?.[org];
    const home = ORG_AREA_PAGES.find((p) => p.path === own?.home && rights.has(p.right));
    const page = PROJECT_PAGES.find((p) => `${project}/${p.path}` === own?.project && (!may || may.has(p.right)));
    const settings = ORG_SETTINGS_PAGES.find((p) => p.path === own?.settings && (!p.right || rights.has(p.right)));
    const instance = admin ? INSTANCE_PAGES.find((p) => INSTANCE + p.path === own?.settings) : undefined;
    onLeft({
      ...(home?.path ? { home: `${orgPath(org)}/${home.path}` } : {}),
      ...(project && page?.path ? { project: `${projectPath(org, project)}/${page.path}` } : {}),
      ...(settings ? { settings: `/settings/orgs/${org}/${settings.path}` } : instance ? { settings: `/settings/instance/${instance.path}` } : {}),
    });
  }, [org, project, pathname, rights, may, admin, onLeft]);
}
