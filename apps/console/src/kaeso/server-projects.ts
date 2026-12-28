import type { McpServerView, ProjectView } from "~/api/generated/types";
import { t } from "~/i18n";

export interface Using {
  projects: ProjectView[];
  /** How many more use it that the reader may not see; the gateway gives no more of them than an id, which nobody reads. */
  unseen: number;
}

/**
 * The projects that can use a server, of `all` the reader may see, archived ones too. An archived project still
 * has its servers in the answer, but it is archived for good and its portal answers nobody, so it isn't counted.
 */
export function usingServer(server: Pick<McpServerView, "projects">, all: readonly ProjectView[]): Using {
  const known = new Map(all.map((p) => [p.id, p]));
  const found = server.projects.map((id) => known.get(id));
  return { projects: found.filter((p) => p !== undefined && !p.archived_at) as ProjectView[], unseen: found.filter((p) => !p).length };
}

export const countOf = (using: Using): number => using.projects.length + using.unseen;

/** Their names on one line; nothing where no project uses it. */
export function namesOf({ projects, unseen }: Using): string | undefined {
  const names = projects.map((p) => p.name).join(t("orgHome.listSeparator", ", "));
  if (!unseen) return names || undefined;
  return names
    ? t("orgHome.namesAndMore", "{names} and {count} more", { names, count: unseen })
    : t("orgHome.mcp.unseenProjects", "{count, plural, one {# project} other {# projects}} you can't see", { count: unseen });
}
