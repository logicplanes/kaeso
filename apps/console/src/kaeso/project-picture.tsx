import { useQuery } from "@tanstack/react-query";
import { Avatar, seriesColors } from "@logicplanes/kaeso-ui";
import type { ProjectView } from "~/api/generated/types";
import { orgProjectsQuery } from "~/api/queries/projects";

type Listed = Pick<ProjectView, "id" | "created_at">;

export function projectColors(projects: readonly Listed[] | undefined): Map<string, string> {
  const ids = [...(projects ?? [])].sort((a, b) => a.created_at.localeCompare(b.created_at) || a.id.localeCompare(b.id)).map((p) => p.id);
  // A lone series gets the palette's first colour; the second id keeps a lone project on the colour it has among others.
  const colors = ids.length ? seriesColors(ids.length === 1 ? [...ids, ""] : ids) : new Map<string, string>();
  colors.delete("");
  return colors;
}

export function useProjectColors(org: string): Map<string, string> {
  return projectColors(useQuery({ ...orgProjectsQuery(org), enabled: !!org }).data);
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
