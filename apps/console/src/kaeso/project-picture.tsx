import { useEffect, useSyncExternalStore } from "react";
import { useQuery } from "@tanstack/react-query";
import { Avatar, SWATCHES } from "@logicplanes/kaeso-ui";
import type { ProjectView } from "~/api/generated/types";
import { orgProjectsQuery } from "~/api/queries/projects";

const swatch = (i: number) => SWATCHES[i % SWATCHES.length] ?? "";
type Listed = Pick<ProjectView, "id" | "created_at"> & { avatar_url?: string | null | undefined };

/**
 * One colour per project, the same in its tile, the sidebar and every chart, given out in order of creation among all of
 * the organization's projects, archived ones too: each takes the swatch of its place, or with a picture the swatch
 * nearest the picture's colour, unless an older project holds it, and then the next free one. A newer project never
 * takes an older one's colour, so creating or archiving a project moves no other.
 */
export function projectColors(
  projects: readonly Listed[] | undefined,
  nearOf: (url: string) => readonly number[] | undefined = () => undefined,
): Map<string, string> {
  const sorted = [...(projects ?? [])].sort((a, b) => a.created_at.localeCompare(b.created_at) || a.id.localeCompare(b.id));
  const out = new Map<string, string>();
  const taken = new Set<number>();
  const n = SWATCHES.length;
  for (const [i, p] of sorted.entries()) {
    const near = (p.avatar_url ? nearOf(p.avatar_url) : undefined) ?? [];
    const wanted = near.length ? near : Array.from({ length: n }, (_, k) => (i + k) % n);
    const pick = wanted.find((k) => !taken.has(k)) ?? wanted[0] ?? i % n;
    taken.add(pick);
    out.set(p.id, swatch(pick));
  }
  return out;
}

// The swatches nearest each picture's colour; null while it loads, or for one whose colour can't be read.
const nearest = new Map<string, readonly number[] | null>();
const listeners = new Set<() => void>();
let measured = 0;

function measure(url: string) {
  if (nearest.has(url) || typeof Image === "undefined") return;
  nearest.set(url, null);
  void import("./picture-swatch")
    .then((m) => m.pictureSwatches(url))
    .then((near) => {
      if (!near?.length) return;
      nearest.set(url, near);
      measured += 1;
      for (const l of listeners) l();
    });
}

const measuredSoFar = () => measured;
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};

/** The colours of a list of all of an organization's projects, such as the one an instance admin gets. */
export function useColorsOf(projects: readonly Listed[] | undefined): Map<string, string> {
  const key = (projects ?? []).flatMap((p) => (p.avatar_url ? [p.avatar_url] : [])).join(" ");
  useEffect(() => {
    for (const url of key.split(" ")) if (url) measure(url);
  }, [key]);
  useSyncExternalStore(subscribe, measuredSoFar);
  return projects ? colorsOf(projects) : NONE;
}

export function useProjectColors(org: string): Map<string, string> {
  // A list that failed is asked for again by the page that needs it, not by each picture as it mounts: a page that draws
  // its rows anew while it loads would never stop asking.
  return useColorsOf(useQuery({ ...orgProjectsQuery(org, true), enabled: !!org, retryOnMount: false }).data);
}

const NONE = new Map<string, string>();
const colored = new WeakMap<readonly Listed[], { at: number; colors: Map<string, string> }>();

// Every picture in a list asks for its colour, and giving them out sorts all projects: once for a list of them and the
// pictures measured so far, not once a picture.
function colorsOf(projects: readonly Listed[]): Map<string, string> {
  const known = colored.get(projects);
  if (known?.at === measured) return known.colors;
  const colors = projectColors(projects, (url) => nearest.get(url) ?? undefined);
  colored.set(projects, { at: measured, colors });
  return colors;
}

export function ProjectPicture({
  org,
  project,
  size = 20,
}: {
  org: string;
  project: Pick<ProjectView, "id" | "name" | "avatar_url"> | undefined;
  size?: 20 | 24;
}) {
  const color = useProjectColors(org).get(project?.id ?? "");
  return (
    <Avatar
      name={project?.name ?? ""}
      {...(project?.avatar_url ? { src: project.avatar_url } : {})}
      {...(color ? { color } : {})}
      kind="org"
      size={size}
      decorative
    />
  );
}
