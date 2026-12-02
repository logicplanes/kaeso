import { useEffect, useSyncExternalStore } from "react";
import { useQuery } from "@tanstack/react-query";
import { Avatar, SWATCHES, nearestSwatches } from "@logicplanes/kaeso-ui";
import type { ProjectView } from "~/api/generated/types";
import { orgProjectsQuery } from "~/api/queries/projects";

type Rgb = readonly [number, number, number];

const swatch = (i: number) => SWATCHES[i % SWATCHES.length] ?? "";
type Listed = Pick<ProjectView, "id" | "created_at"> & { avatar_url?: string | null | undefined };

/**
 * One colour per project, the same in its tile, the sidebar and every chart: the swatch of its place among all of the
 * organization's projects, archived ones too, by creation, so a new or archived project never moves another's. A
 * project with a picture takes the free swatch nearest the picture's colour instead, so its bars look like its picture.
 */
export function projectColors(projects: readonly Listed[] | undefined, toneOf: (url: string) => Rgb | undefined = () => undefined): Map<string, string> {
  const sorted = [...(projects ?? [])].sort((a, b) => a.created_at.localeCompare(b.created_at) || a.id.localeCompare(b.id));
  const out = new Map<string, string>();
  const pictured: { id: string; near: number[] }[] = [];
  for (const [i, p] of sorted.entries()) {
    const tone = p.avatar_url ? toneOf(p.avatar_url) : undefined;
    const near = tone ? nearestSwatches(tone) : [];
    if (near.length) pictured.push({ id: p.id, near });
    else out.set(p.id, swatch(i));
  }
  const taken = new Set(out.values());
  for (const { id, near } of pictured) {
    const color = swatch(near.find((i) => !taken.has(swatch(i))) ?? near[0] ?? 0);
    taken.add(color);
    out.set(id, color);
  }
  return out;
}

const tones = new Map<string, Rgb | null>();
const listeners = new Set<() => void>();
let measured = 0;

// The picture's colour: its pixels averaged, the more colourful ones counting more, as a 16px drawing of it holds them.
function measure(url: string) {
  if (tones.has(url) || typeof Image === "undefined") return;
  tones.set(url, null);
  const img = new Image();
  img.onload = () => {
    const canvas = document.createElement("canvas");
    canvas.width = canvas.height = 16;
    const g = canvas.getContext("2d", { willReadFrequently: true });
    if (!g) return;
    g.drawImage(img, 0, 0, 16, 16);
    let px: Uint8ClampedArray;
    try {
      px = g.getImageData(0, 0, 16, 16).data;
    } catch {
      // A picture from another origin taints the canvas; its project keeps the swatch of its place.
      return;
    }
    let [r, gr, b, weight] = [0, 0, 0, 0];
    for (let i = 0; i + 3 < px.length; i += 4) {
      const [R = 0, G = 0, B = 0, A = 0] = px.subarray(i, i + 4);
      if (A < 128) continue;
      const w = Math.max(R, G, B) - Math.min(R, G, B) + 8;
      [r, gr, b, weight] = [r + R * w, gr + G * w, b + B * w, weight + w];
    }
    if (!weight) return;
    tones.set(url, [r / weight, gr / weight, b / weight]);
    measured += 1;
    for (const l of listeners) l();
  };
  img.src = url;
}

const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};

export function useProjectColors(org: string): Map<string, string> {
  const projects = useQuery({ ...orgProjectsQuery(org, true), enabled: !!org }).data;
  const urls = (projects ?? []).flatMap((p) => (p.avatar_url ? [p.avatar_url] : []));
  const key = urls.join(" ");
  useEffect(() => {
    for (const url of key.split(" ")) if (url) measure(url);
  }, [key]);
  useSyncExternalStore(
    subscribe,
    () => measured,
    () => 0,
  );
  return projectColors(projects, (url) => tones.get(url) ?? undefined);
}

export function ProjectPicture({ org, project }: { org: string; project: Pick<ProjectView, "id" | "name" | "avatar_url"> | undefined }) {
  const color = useProjectColors(org).get(project?.id ?? "");
  return (
    <Avatar
      name={project?.name ?? ""}
      {...(project?.avatar_url ? { src: project.avatar_url } : {})}
      {...(color ? { color } : {})}
      kind="org"
      size={20}
      decorative
    />
  );
}
