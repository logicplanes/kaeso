import { useEffect } from "react";
import { useQueryClient, type QueryClient } from "@tanstack/react-query";
import { useRouter, type AnyRouter } from "@tanstack/react-router";
import { useOrgRights } from "~/auth/session";
import { placeOf } from "./areas";
import { useProjectPages } from "./project-pages";
import { ORG_AREA_PAGES } from "./pages";
import { useShown } from "./shown-place";
import { savesData } from "./still";
import { later } from "./use-phone";

// Where people go next most often, the first one first. The others come when somebody points at them.
const FROM_ORG = ["", "providers", "analytics"];
const FROM_PROJECT = ["logs", "", "models", "analytics", "playground", "keys"];

const LOOK_MS = 200;
/** The pages each console has fetched, so that none is asked for twice. */
const fetched = new WeakMap<AnyRouter, Set<string>>();

const nothingLoads = async (queryClient: QueryClient) => {
  while (document.hidden || queryClient.isFetching()) await new Promise((resolve) => setTimeout(resolve, LOOK_MS));
};

/** Fetches the pages' code, one page after the other and each only while nothing else loads. */
async function fetchPages(router: AnyRouter, queryClient: QueryClient, paths: string[], left: () => boolean) {
  const known = fetched.get(router) ?? new Set<string>();
  fetched.set(router, known);
  for (const path of paths) {
    await nothingLoads(queryClient);
    if (left() || savesData() || !navigator.onLine) return;
    const [branch] = router.getMatchedRoutes(path);
    const page = branch.at(-1)?.id;
    if (!page || known.has(page)) continue;
    known.add(page);
    const loaded = await Promise.allSettled(branch.map((route) => router.loadRouteChunk(route)));
    // After an update the files of this tab are gone; the next press says so.
    if (loaded.some(({ status }) => status === "rejected")) return;
  }
}

function useFetched(paths: string[]) {
  const router = useRouter();
  const queryClient = useQueryClient();
  const all = paths.join(" ");
  useEffect(() => {
    if (!all) return;
    let left = false;
    const timer = setTimeout(() => void fetchPages(router, queryClient, all.split(" "), () => left), later());
    return () => {
      left = true;
      clearTimeout(timer);
    };
  }, [router, queryClient, all]);
}

const inOrder = (order: string[], pages: { path: string }[], base: string) =>
  order.filter((path) => pages.some((p) => p.path === path)).map((path) => (path ? `${base}/${path}` : base));

function FromProject({ org, project }: { org: string; project: string }) {
  useFetched(inOrder(FROM_PROJECT, useProjectPages(org, project), `/orgs/${org}/projects/${project}`));
  return null;
}

function FromOrg({ org }: { org: string }) {
  const rights = useOrgRights(org);
  const pages = inOrder(
    FROM_ORG,
    ORG_AREA_PAGES.filter((p) => rights.has(p.right)),
    `/orgs/${org}`,
  );
  // Which project doesn't matter: its overview is the same code.
  useFetched(pages.length ? [`/orgs/${org}/projects/next`, ...pages] : []);
  return null;
}

/** Brings the code of the pages somebody is likely to open next, once theirs has been there for a while, so that a press finds it. */
export function NextPages() {
  const { org, project, area } = placeOf(useShown().pathname);
  if (!org || area === "settings") return null;
  return project ? <FromProject org={org} project={project} /> : <FromOrg org={org} />;
}
