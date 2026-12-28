import { Link, Status } from "@logicplanes/kaeso-ui";
import type { ProjectMcpServerView, ProjectToolView } from "~/api/generated/types";
import { useNeedsRight } from "~/auth/needs-right";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { projectServerWord, statusWord, type Word } from "./mcp-servers";

/** How many of a server's tools the project really offers: one that waits for review isn't, also where its switch will be on again. */
export const offeredOf = (s: ProjectMcpServerView, tools: readonly ProjectToolView[] | undefined): number =>
  tools ? tools.filter((x) => x.server === s.id && x.offered).length : s.tools_on;

/** What a server needs someone to do, the most pressing first: sign in again, look why it fails, review what it changed. */
export function needsOf(s: ProjectMcpServerView): Word[] {
  const word = projectServerWord(s);
  const status = statusWord(s.status);
  return [
    ...(word.tone === "warning" ? [word] : status.tone === "danger" ? [status] : []),
    ...(s.tools_held > 0
      ? [
          {
            tone: "warning" as const,
            label: t("project.tools.toReview", "{count, plural, one {# waits for review} other {# wait for review}}", { count: s.tools_held }),
          },
        ]
      : []),
  ];
}

/**
 * A server's state in one line. What needs someone leads to the organization's page of the server, where it is done, for whoever may
 * do it; everybody else reads why they can't; `first` leaves it at the most pressing, for a phone. A server that needs nothing says how its
 * calls sign in, unless `quiet` leaves that out.
 */
export function ServerState({ org, server, quiet = false, first = false }: { org: string; server: ProjectMcpServerView; quiet?: boolean; first?: boolean }) {
  const canManage = useOrgRights(org).has("mcp_servers.manage");
  const needs = useNeedsRight(org);
  const open = needsOf(server).slice(0, first ? 1 : undefined);
  if (open.length === 0) {
    if (quiet) return null;
    const word = projectServerWord(server);
    return (
      <Status tone={word.tone} size="sm">
        {word.label}
      </Status>
    );
  }
  return open.map((w) =>
    canManage ? (
      // Underlined, which tells it from the same words on a tool, where they lead nowhere.
      <Status key={w.label} tone={w.tone} size="sm">
        <Link variant="action" href={`/orgs/${org}/mcp-servers?server=${server.id}`}>
          {w.label}
        </Link>
      </Status>
    ) : (
      <Status key={w.label} tone={w.tone} size="sm" hint={needs("mcp_servers.manage")}>
        {w.label}
      </Status>
    ),
  );
}
