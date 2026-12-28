import { memo, useMemo, useState } from "react";
import { Button, Empty, Link, List, Menu, Status, Text, icons, type ListGroup } from "@logicplanes/kaeso-ui";
import type { ProjectMcpServerView, ProjectToolView } from "~/api/generated/types";
import { useNeedsRight } from "~/auth/needs-right";
import { useProjectRights } from "~/auth/rights";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";
import { hintsOf } from "~/kaeso/mcp-servers";
import { SavedSwitch } from "~/kaeso/saved-switch";
import { ServerState, needsOf } from "~/kaeso/server-state";
import { Calls, DestructiveBadge, ServerMark, ToolTitle } from "~/kaeso/tool-facts";
import { nameParts, whatItDoes } from "~/kaeso/tool-text";
import type { SearchPatch } from "~/search";
import { usePhone } from "~/shell/use-phone";
import { useFolds } from "./folds";
import { stateOf } from "./tool-state";
import type { ToolsSearch } from "./tools-page";
import { useToolSwitches } from "./use-tool-switches";

const NAME = { character: 8, min: 120, max: 280 };
const NONE: ReadonlySet<string> = new Set();

// Below this one sees every tool in a few turns of the wheel; from here on the servers' heads are the better first look.
const FOLDS_FROM = 40;

/** The servers that start folded: with many tools all of them but those that need someone. */
function foldedAtFirst(tools: readonly ReadTool[], servers: readonly ProjectMcpServerView[]): string[] {
  if (tools.length < FOLDS_FROM || servers.length < 2) return [];
  return servers.filter((s) => needsOf(s).length === 0).map((s) => s.id);
}

/** What sets a tool apart from the others: that it waits, or that it can destroy something. */
function ToolMarks({ tool }: { tool: ProjectToolView }) {
  return (
    <>
      {tool.state === "changed" && (
        <Status tone="warning" size="sm">
          {t("project.tools.waitsForReview", "Waits for review")}
        </Status>
      )}
      <DestructiveBadge annotations={tool.annotations} />
    </>
  );
}

/** One control for a server's tools: how many are on, and in its menu all of them. While a filter hides some, it speaks of those it shows. */
function AllOfServer({
  server,
  tools,
  some,
  canManage,
  busy,
  onSwitch,
}: {
  server: ProjectMcpServerView;
  tools: ProjectToolView[];
  some: boolean;
  canManage: boolean;
  busy: boolean;
  onSwitch: (tools: ProjectToolView[], enabled: boolean) => void;
}) {
  const count = t("project.tools.onCount", "{on} of {total} on", { on: server.tools_on, total: server.tools });
  // A tool that waits for review can be turned off like any other, but not on.
  const active = tools.filter((x) => x.state === "active");
  const on = tools.filter((x) => x.enabled);
  if (!canManage || (active.length === 0 && on.length === 0))
    return (
      <Text variant="small" tone="secondary" tabular>
        {count}
      </Text>
    );
  const off = active.filter((x) => !x.enabled);
  return (
    // Its words end where the rows' switches do; the button's own room reaches past them.
    <span className="-me-8 flex shrink-0">
      <Menu>
        <Menu.Trigger>
          <Button
            variant="ghost"
            size="xs"
            trailingIcon={icons.chevronDown}
            loading={busy}
            aria-label={t("project.tools.allOfServer", "{count}: every tool of {server}", { count, server: server.name })}
          >
            {count}
          </Button>
        </Menu.Trigger>
        <Menu.Content align="end">
          <Menu.Item disabled={off.length === 0} onClick={() => onSwitch(off, true)}>
            {some ? t("project.tools.shownOn", "Turn on the {count} shown", { count: active.length }) : t("project.tools.allOn", "Turn all on")}
          </Menu.Item>
          <Menu.Item disabled={on.length === 0} onClick={() => onSwitch(on, false)}>
            {some ? t("project.tools.shownOff", "Turn off the {count} shown", { count: tools.length }) : t("project.tools.allOff", "Turn all off")}
          </Menu.Item>
        </Menu.Content>
      </Menu>
    </span>
  );
}

export interface ReadTool {
  tool: ProjectToolView;
  /** Its name for clients without its server's prefix. */
  name: string;
  does: string | undefined;
  /** Everything a search looks through; the breaks keep a word from being found across two of them. */
  text: string;
}

// Worked out once for each answer of the gateway, not with every key someone types.
export const readTool = (tool: ProjectToolView): ReadTool => ({
  tool,
  name: nameParts(tool.exposed_name, tool.server_handle).name,
  does: whatItDoes(tool),
  text: [tool.exposed_name, tool.name, tool.title ?? "", tool.description].join("\n").toLocaleLowerCase(),
});

interface ToolRowsProps {
  org: string;
  project: string;
  search: ToolsSearch;
  setSearch: (patch: SearchPatch<ToolsSearch>) => void;
  query: string;
  onClearQuery: () => void;
  facts: readonly ReadTool[];
  servers: readonly ProjectMcpServerView[];
  loading: boolean;
}

/** A project's tools under their servers. Drawn anew for what the search finds, not for every key that is typed into it. */
export const ToolRows = memo(function ToolRows({ org, project, search, setSearch, query, onClearQuery, facts, servers, loading }: ToolRowsProps) {
  const needs = useNeedsRight(org, project);
  const canManage = useProjectRights(org, project).has("tools.manage");
  const reason = canManage ? undefined : needs("tools.manage");
  const phone = usePhone();
  const switches = useToolSwitches(org, project);
  const shown = useMemo(() => {
    const words = query.toLocaleLowerCase().split(/\s+/).filter(Boolean);
    return facts.filter(
      ({ tool: x, text }) =>
        (!search.server || x.server === search.server) &&
        (!search.state || stateOf(x) === search.state) &&
        (!search.hint || hintsOf(x.annotations).includes(search.hint)) &&
        words.every((w) => text.includes(w)),
    );
  }, [facts, query, search.server, search.state, search.hint]);

  // Until both lists are there nothing is folded or drawn, so the page is put together once.
  const [folded, setFolded] = useFolds(project, loading ? undefined : foldedAtFirst(facts, servers));
  // A search opens what it finds; what is folded while it lasts is folded for it alone.
  const [foldedHits, setFoldedHits] = useState<{ of: string; ids: ReadonlySet<string> }>({ of: "", ids: new Set() });
  const asked = JSON.stringify([query, search.server, search.state, search.hint]);
  const filtering = facts.length > 0 && !!(query || search.server || search.state || search.hint);
  const counted = !phone && facts.some((x) => x.tool.calls_7d != null);
  // As wide as the longest name of the project needs, not of what a search leaves: the columns stand still while one types.
  const nameWidth = useMemo(() => Math.min(NAME.max, Math.max(NAME.min, NAME.character * Math.max(0, ...facts.map((x) => x.name.length)))), [facts]);

  const groups: ListGroup[] = servers.flatMap((s) => {
    const items = shown.filter((x) => x.tool.server === s.id);
    if (items.length === 0) return [];
    return [
      {
        id: s.id,
        title: phone ? (
          <Text variant="touch" weight="medium">
            {s.name}
          </Text>
        ) : (
          s.name
        ),
        leading: <ServerMark name={s.name} />,
        state: <ServerState org={org} server={s} quiet />,
        ...(counted ? { date: <Calls count={s.calls_7d} /> } : {}),
        end: (
          <AllOfServer
            server={s}
            tools={items.map((x) => x.tool)}
            some={items.length < s.tools}
            canManage={canManage}
            busy={switches.isPending}
            onSwitch={(list, enabled) => switches.mutate({ server: s.name, tools: list, enabled })}
          />
        ),
        items: items.map(({ tool: x, name, does }) => {
          const marks = <ToolMarks tool={x} />;
          const client = (
            <Text mono variant="small" tone="secondary" truncate={name.length * NAME.character > NAME.max}>
              {name}
            </Text>
          );
          return {
            id: x.id,
            textValue: x.exposed_name,
            title: (
              <ToolTitle does={does} name={name} off={!x.enabled} phone={phone}>
                {!phone && marks}
              </ToolTitle>
            ),
            ...(phone
              ? {
                  subtitle: (
                    <span className="flex min-w-0 items-center gap-8">
                      {does && <span className="min-w-0 truncate">{client}</span>}
                      {/* A badge is higher than the line it stands on; the row isn't. */}
                      <span className="-my-2 flex shrink-0 items-center gap-8">{marks}</span>
                    </span>
                  ),
                }
              : { column: does ? client : "" }),
            ...(counted ? { date: <Calls count={x.calls_7d} /> } : {}),
            end: (
              <SavedSwitch
                size={phone ? "md" : "sm"}
                aria-label={t("project.tools.offer", "Offer {tool}", { tool: x.exposed_name })}
                checked={x.enabled}
                disabled={!canManage || (x.state !== "active" && !x.enabled)}
                {...(reason
                  ? { disabledReason: reason }
                  : x.state !== "active" && !x.enabled
                    ? { disabledReason: t("project.tools.waitsForReview", "Waits for review") }
                    : {})}
                save={(enabled) => switches.mutateAsync({ tools: [x], enabled })}
              />
            ),
          };
        }),
      },
    ];
  });

  return (
    <List
      density={phone ? "comfortable" : "default"}
      aria-label={t("project.tools.title", "Tools")}
      headings={{
        title: t("project.tools.whatItDoes", "What it does"),
        column: t("common.name", "Name"),
        date: t("project.tools.calls7dShort", "Calls, 7 days"),
        end: t("project.tools.state.on", "On"),
      }}
      columnWidth={nameWidth}
      // Every row is as high as the next, so a list this long can be drawn piece by piece without a jump.
      virtualizeAbove={50}
      groups={groups}
      collapsed={filtering ? (foldedHits.of === asked ? foldedHits.ids : NONE) : folded}
      onCollapsedChange={(ids) => {
        if (filtering) setFoldedHits({ of: asked, ids });
        else
          setFolded(
            ids,
            servers.map((s) => s.id),
          );
      }}
      loading={loading}
      activeRowId={search.tool}
      onOpen={(item) => setSearch({ tool: item.id })}
      ghost={{ marks: true, end: true, date: !phone, subtitle: phone }}
      empty={
        filtering ? (
          <Empty
            title={t("project.tools.noMatches", "No tools match these filters")}
            description={t("project.tools.noMatchesHint", "Clear the search and filters to see every tool.")}
            actions={
              <Button
                size="sm"
                onClick={() => {
                  onClearQuery();
                  setSearch({ server: undefined, state: undefined, hint: undefined });
                }}
              >
                {t("project.tools.clearFilters", "Clear filters")}
              </Button>
            }
          />
        ) : (
          <Empty
            title={t("project.tools.empty", "No tools yet")}
            description={t("project.tools.emptyHint", "Use one of your organization's MCP servers to offer its tools here.")}
            actions={
              <>
                <Button size="sm" onClick={() => setSearch({ tab: "servers" })}>
                  {t("project.tools.useServer", "Use a server")}
                </Button>
                <Link variant="action" href={docsPage("/console/tools")} external>
                  {t("project.tools.readAbout", "Read about tools")}
                </Link>
              </>
            }
          />
        )
      }
    />
  );
});
