import { useQuery } from "@tanstack/react-query";
import { Avatar, seriesColors } from "@logicplanes/kaeso-ui";
import type { ProjectView } from "~/api/generated/types";
import { orgProjectsQuery } from "~/api/queries/projects";

type Listed = Pick<ProjectView, "id" | "created_at">;

// In the order the projects were created, so a new project never changes the colour of an older one.
export function projectColors(projects: readonly Listed[] | undefined): Map<string, string> {
  const ids = [...(projects ?? [])].sort((a, b) => a.created_at.localeCompare(b.created_at) || a.id.localeCompare(b.id)).map((p) => p.id);
  return ids.length ? seriesColors(ids) : new Map();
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
