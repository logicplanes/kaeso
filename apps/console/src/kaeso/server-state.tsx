import { Link, Status } from "@logicplanes/kaeso-ui";
import type { ProjectMcpServerView, ProjectToolView } from "~/api/generated/types";
import { useNeedsRight } from "~/auth/needs-right";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { projectServerWord, statusWord, type Word } from "./mcp-servers";

/** What waits, in the same words wherever it is said. */
export const toReview = (count: number): string =>
  t("project.tools.toReview", "{count, plural, one {# waits for review} other {# wait for review}}", { count });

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
            label: toReview(s.tools_held),
          },
        ]
      : []),
  ];
}

/** What someone has to do at a server: a link to the organization's page of it for whoever may, for everybody else a word with the reason. */
export function Need({ org, server, word }: { org: string; server: string; word: Word }) {
  const canManage = useOrgRights(org).has("mcp_servers.manage");
  const needs = useNeedsRight(org);
  return canManage ? (
    <Status tone={word.tone} size="sm">
      <Link variant="action" href={`/orgs/${org}/mcp-servers?server=${server}`}>
        {word.label}
      </Link>
    </Status>
  ) : (
    <Status tone={word.tone} size="sm" hint={needs("mcp_servers.manage")}>
      {word.label}
    </Status>
  );
}

/**
 * A server's state in one line: what needs someone, `first` only the most pressing, for a phone. A server that needs nothing says how
 * its calls sign in, unless `quiet` leaves that out.
 */
export function ServerState({ org, server, quiet = false, first = false }: { org: string; server: ProjectMcpServerView; quiet?: boolean; first?: boolean }) {
  const open = needsOf(server).slice(0, first ? 1 : undefined);
  if (open.length > 0) return open.map((w) => <Need key={w.label} org={org} server={server.id} word={w} />);
  if (quiet) return null;
  const word = projectServerWord(server);
  return (
    <Status tone={word.tone} size="sm">
      {word.label}
    </Status>
  );
}
