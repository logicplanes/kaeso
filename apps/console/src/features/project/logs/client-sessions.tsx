import { timeTaken } from "~/format/time-taken";
import { SummaryFacts } from "~/kaeso/summary-facts";
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Badge, Collapsible, Segmented, Text, Waterfall, type FilterChipChoice, type WaterfallRow } from "@logicplanes/kaeso-ui";
import { formatDate, formatNumber, formatPercent, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { ClientGroupView, LogView } from "~/api/generated/types";
import { logSessionsQuery, type LogFilters } from "~/api/queries/logs";
import { clientLabel } from "~/format/clients";
import { shownCost } from "~/format/currency";
import { locale, t } from "~/i18n";
import { common } from "~/i18n/common";
import type { SearchPatch } from "~/search";
import { SessionStop, stopReach } from "./session-stop";

/** The request kinds Claude Code names; a client may send others, which show as they came. */
export const REQUEST_CLASSES = ["main", "subagent", "workflow", "compaction", "auxiliary"] as const;

export function requestClassLabel(c: string): string {
  switch (c) {
    case "main":
      return t("logs.session.class.main", "Main conversation");
    case "subagent":
      return t("logs.session.class.subagent", "Subagent");
    case "workflow":
      return t("logs.session.class.workflow", "Workflow");
    case "compaction":
      return t("logs.session.class.compaction", "Compaction");
    case "auxiliary":
      return t("logs.session.class.auxiliary", "Side request");
    default:
      return c;
  }
}

/** Request kinds in the order Claude Code names them, any other after them by name. */
function byKind(a: string, b: string): number {
  const rank = (c: string) => {
    const i = (REQUEST_CLASSES as readonly string[]).indexOf(c);
    return i < 0 ? REQUEST_CLASSES.length : i;
  };
  return rank(a) - rank(b) || a.localeCompare(b);
}

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const HEX = /^[0-9a-f]{12,}$/i;
const LONGEST = 24;

/** A client's id as short as it stays recognizable: the first 8 characters of a UUID or a long hex id, any other id cut at 24. */
/** The coding tools of a session or agent, such as "Claude Code and Codex". */
export function toolsLabel(tools: readonly string[]): string {
  return new Intl.ListFormat(locale(), { type: "conjunction" }).format(tools);
}

const toolsOf = (g: ClientGroupView): string[] => [...g.clients.map(clientLabel), ...g.other_clients];

export function shortId(id: string): string {
  if (UUID.test(id) || HEX.test(id)) return id.slice(0, 8);
  return id.length > LONGEST ? `${id.slice(0, LONGEST - 1)}…` : id;
}

/** An agent by its type and id; the session's main agent when it has no id. */
export function agentLabel(id: string | null | undefined, type: string | null | undefined): string {
  if (!id) return t("logs.session.mainAgent", "Main agent");
  return type ? t("logs.session.agentOfType", "{type} · {id}", { type, id: shortId(id) }) : shortId(id);
}

// The log has no list of every session, so the filters offer those of the requests loaded and the one in the address, as
// they do tags; a session's prompts and agents only once a session is chosen.
export function sessionChoices(rows: readonly LogView[], current: string | undefined): FilterChipChoice[] {
  const ids = new Set(rows.flatMap((r) => (r.client_session ? [r.client_session.id] : [])));
  if (current) ids.add(current);
  return [...ids].map((id) => ({ value: id, label: shortId(id) }));
}

export function sessionPromptChoices(rows: readonly LogView[], session: string | undefined, current: string | undefined): FilterChipChoice[] {
  const ids = new Set(rows.flatMap(({ client_session: c }) => (c && c.id === session && c.prompt_id ? [c.prompt_id] : [])));
  if (current) ids.add(current);
  return [...ids].map((id) => ({ value: id, label: shortId(id) }));
}

export function sessionAgentChoices(rows: readonly LogView[], session: string | undefined, current: string | undefined): FilterChipChoice[] {
  const agents = new Map(rows.flatMap(({ client_session: c }) => (c && c.id === session && c.agent_id ? [[c.agent_id, c.agent_type] as const] : [])));
  const choices = [...agents].map(([id, type]) => ({ value: id, label: agentLabel(id, type) }));
  return current && !agents.has(current) ? [...choices, { value: current, label: shortId(current) }] : choices;
}

export function requestClassChoices(current: string | undefined): FilterChipChoice[] {
  const classes: string[] = [...REQUEST_CLASSES];
  if (current && !classes.includes(current)) classes.push(current);
  return classes.map((c) => ({ value: c, label: requestClassLabel(c) }));
}

type By = "prompt" | "agent";

/** What a row of the session's breakdown narrows the list to; choosing the shown one again widens it back. */
export type SessionPick = SearchPatch<Pick<LogFilters, "client_prompt" | "client_agent">>;

const NONE = "";
// Past this span, ticks that count seconds from the start stop helping; the time of day reads better.
const CLOCK_FROM = 2 * 60 * 60 * 1000;

const tokensOf = (g: ClientGroupView) => g.input_tokens + g.cache_read_tokens + g.cache_write_tokens + g.output_tokens;

function totals(g: ClientGroupView): string {
  return t("logs.session.totals", "{requests, plural, one {# request} other {# requests}} · {tokens} tokens", {
    requests: g.requests,
    tokens: formatTokens(tokensOf(g)),
  });
}

function cost(g: ClientGroupView): string {
  const { money, amount } = shownCost(g);
  return g.cost_unknown > 0 ? t("logs.session.costAtLeast", "At least {cost}", { cost: money.cost(amount) }) : money.cost(amount);
}

const amountOf = (g: ClientGroupView) => Number(shownCost(g).amount);

function failed(g: ClientGroupView) {
  return g.failed > 0 ? <Badge tone="danger">{t("logs.session.failedCount", "{count} failed", { count: formatNumber(g.failed) })}</Badge> : undefined;
}

function span(g: ClientGroupView): Pick<WaterfallRow, "start" | "end"> {
  return { start: Date.parse(g.first_at), end: Date.parse(g.ended_at) };
}

function share(g: ClientGroupView, whole: number): number | undefined {
  return whole > 0 ? amountOf(g) / whole : undefined;
}

const allFailed = (g: ClientGroupView) => g.requests > 0 && g.failed === g.requests;

/** The session's prompts in the order they were typed, then its requests of no prompt, as a thin line, as they came apart rather than in one run. */
export function promptRows(groups: readonly ClientGroupView[], whole: number): WaterfallRow[] {
  let n = 0;
  return [...groups.filter((g) => g.id), ...groups.filter((g) => !g.id)].map((g) => {
    const label = g.id ? t("logs.session.promptNumber", "Prompt {n}", { n: formatNumber(++n) }) : t("logs.session.noPrompt", "Without a prompt");
    const kinds = [...g.request_classes].sort(byKind).map(requestClassLabel);
    return {
      id: g.id ?? NONE,
      label,
      badges: failed(g),
      detail: g.id || kinds.length === 0 ? totals(g) : t("logs.session.withKinds", "{totals} · {kinds}", { totals: totals(g), kinds: kinds.join(", ") }),
      ...span(g),
      quiet: !g.id,
      failed: allFailed(g),
      // The list has no filter for the requests of no prompt.
      opens: !!g.id,
      value: cost(g),
      share: share(g, whole),
    };
  });
}

/**
 * The session's agents as the tree they ran in: the main agent first, each subagent under the agent that started it (the main
 * agent unless the client named another), siblings in the order they started.
 */
export function agentRows(groups: readonly ClientGroupView[], whole: number): WaterfallRow[] {
  const main = groups.find((g) => !g.id);
  const known = new Set(groups.flatMap((g) => (g.id ? [g.id] : [])));
  const parentOf = (g: ClientGroupView): string | null => {
    if (!g.id) return null;
    if (g.parent_agent_id && g.parent_agent_id !== g.id && known.has(g.parent_agent_id)) return g.parent_agent_id;
    return main ? NONE : null;
  };
  const children = new Map<string | null, ClientGroupView[]>();
  for (const g of groups) {
    if (g === main) continue;
    const p = parentOf(g);
    children.set(p, [...(children.get(p) ?? []), g]);
  }
  // A session of one tool has it in its title.
  const oneTool = new Set(groups.flatMap(toolsOf)).size < 2;
  const rows: WaterfallRow[] = [];
  const seen = new Set<ClientGroupView>();
  const visit = (g: ClientGroupView, depth: number) => {
    if (seen.has(g)) return;
    seen.add(g);
    const label = g.id ? (g.agent_type ?? shortId(g.id)) : t("logs.session.mainAgent", "Main agent");
    const facts = [
      totals(g),
      ...(g.models.length > 0 ? [g.models.join(", ")] : []),
      ...(g.id && g.agent_type ? [shortId(g.id)] : []),
      ...(!oneTool && toolsOf(g).length > 0 ? [toolsLabel(toolsOf(g))] : []),
    ];
    rows.push({
      id: g.id ?? NONE,
      label,
      badges: failed(g),
      detail: facts.join(" · "),
      ...span(g),
      failed: allFailed(g),
      // The list has no filter for the main agent's own requests.
      opens: !!g.id,
      value: cost(g),
      share: share(g, whole),
      depth,
    });
    for (const c of children.get(g.id ?? NONE) ?? []) visit(c, depth + 1);
  };
  if (main) visit(main, 0);
  for (const g of children.get(null) ?? []) visit(g, 0);
  for (const g of groups) visit(g, 0);
  return rows;
}

function SessionStats({ all, prompts, agents }: { all: ClientGroupView | undefined; prompts: number | undefined; agents: number | undefined }) {
  const loading = !all;
  const input = all ? all.input_tokens + all.cache_read_tokens + all.cache_write_tokens : 0;
  const counts =
    prompts !== undefined && agents !== undefined
      ? t("logs.session.counts", "{prompts, plural, one {# prompt} other {# prompts}} · {agents, plural, one {# agent} other {# agents}}", {
          prompts,
          agents,
        })
      : undefined;
  return (
    <SummaryFacts
      aria-label={t("logs.session.stats", "The session in numbers")}
      loading={loading}
      items={[
        {
          label: common.cost(),
          value: all ? cost(all) : "",
          detail:
            all && all.cost_unknown > 0
              ? t("logs.session.unpriced", "{count, plural, one {# request has no price} other {# requests have no price}}", { count: all.cost_unknown })
              : undefined,
        },
        {
          label: common.requests(),
          value: all ? formatNumber(all.requests) : "",
          detail: all && all.failed > 0 ? t("logs.session.failedCount", "{count} failed", { count: formatNumber(all.failed) }) : counts,
        },
        {
          label: common.tokens(),
          value: all ? formatTokens(tokensOf(all)) : "",
          detail:
            all && input > 0 && all.cache_read_tokens > 0
              ? t("logs.session.fromCache", "{share} of input read from the cache", { share: formatPercent(all.cache_read_tokens / input, 0) })
              : undefined,
        },
        {
          label: t("logs.session.time", "Time"),
          value: all ? timeTaken(Date.parse(all.ended_at) - Date.parse(all.first_at)) : "",
          detail: all ? t("logs.session.startedAt", "Started {date}", { date: formatDate(all.first_at, { time: true }) }) : undefined,
        },
      ]}
    />
  );
}

/** Where a session worked, such as "git.example.com/acme/shop on feat/totals". */
export function workspaceLabel(g: Pick<ClientGroupView, "repositories" | "branches">): string {
  const list = new Intl.ListFormat(locale(), { type: "conjunction" });
  const repository = list.format(g.repositories);
  const branch = list.format(g.branches);
  if (!repository) return branch;
  return branch ? t("logs.session.workspace", "{repository} on {branch}", { repository, branch }) : repository;
}

/**
 * One session of a client app such as Claude Code: what it took in all, and its prompts or its agents on one time axis, each a
 * click away from its requests.
 */
export function SessionSummary({
  org,
  project,
  session: id,
  filters,
  onPick,
}: {
  org: string;
  project: string;
  session: string;
  filters: LogFilters;
  onPick: (pick: SessionPick) => void;
}) {
  const { client_prompt: _prompt, client_agent: _agent, client_request_class: _class, ...whole } = filters;
  const session = useQuery(logSessionsQuery(org, project, whole, "session"));
  const prompts = useQuery(logSessionsQuery(org, project, whole, "prompt", "started"));
  const agents = useQuery(logSessionsQuery(org, project, whole, "agent", "started"));
  // Whether a stop reaches the session doesn't depend on the filters: the gateway looks at the same 30 days. Until those
  // load, the filtered summary guesses, so a reported session doesn't show Stop session for a moment.
  const lately = useQuery(logSessionsQuery(org, project, { range: "30d", client_session: id }, "session"));
  const latest = lately.data?.[0] ?? session.data?.[0];
  const reach = latest ? stopReach(latest) : undefined;
  const [by, setBy] = useState<By>(filters.client_agent ? "agent" : "prompt");
  const all = session.data?.[0];
  const sum = all ? amountOf(all) : 0;
  const groups = by === "agent" ? agents : prompts;
  const rows = groups.data ? (by === "agent" ? agentRows(groups.data, sum) : promptRows(groups.data, sum)) : [];
  const chosen = by === "agent" ? filters.client_agent : filters.client_prompt;
  const [only, ...more] = all ? toolsOf(all) : [];
  const tools = more.length === 0 ? only : undefined;
  const label = tools
    ? t("logs.session.titleOfTool", "{tool} session {id}", { tool: tools, id: shortId(id) })
    : t("logs.session.title", "Session {id}", { id: shortId(id) });
  const from = all ? Date.parse(all.first_at) : undefined;
  const to = all ? Date.parse(all.ended_at) : undefined;
  const pick = (row: string) => {
    const next = chosen !== row ? row : undefined;
    onPick(by === "agent" ? { client_agent: next, client_prompt: undefined } : { client_prompt: next, client_agent: undefined });
  };
  return (
    <Collapsible defaultOpen title={label} hint={all ? cost(all) : undefined}>
      <div className="flex flex-col gap-16">
        <SessionStop org={org} project={project} session={id} reach={reach} />
        {all && (all.repositories.length > 0 || all.branches.length > 0) ? (
          <Text as="p" variant="small" tone="secondary" className="break-words">
            {workspaceLabel(all)}
          </Text>
        ) : null}
        <SessionStats all={all} prompts={prompts.data?.filter((g) => g.id).length} agents={agents.data?.length} />
        <div className="flex flex-col gap-8">
          <Segmented
            size="sm"
            aria-label={t("logs.session.groupBy", "Group the session's requests")}
            value={by}
            onValueChange={(v) => setBy(v === "agent" ? "agent" : "prompt")}
            options={[
              { value: "prompt", label: t("logs.session.byPrompt", "By prompt") },
              { value: "agent", label: t("logs.session.byAgent", "By agent") },
            ]}
          />
          {groups.isError ? (
            <Text as="p" variant="small" tone="secondary">
              {t("logs.session.failed", "The session's breakdown couldn't load.")}
            </Text>
          ) : (
            <Waterfall
              aria-label={by === "agent" ? t("logs.session.byAgent", "By agent") : t("logs.session.byPrompt", "By prompt")}
              rows={rows}
              loading={groups.isPending}
              scale={from !== undefined && to !== undefined && to - from > CLOCK_FROM ? "clock" : "elapsed"}
              from={from}
              to={to}
              selected={chosen ?? undefined}
              onOpen={pick}
              empty={t("logs.session.none", "No requests of this session in this range")}
              className="-mx-12"
            />
          )}
        </div>
      </div>
    </Collapsible>
  );
}
