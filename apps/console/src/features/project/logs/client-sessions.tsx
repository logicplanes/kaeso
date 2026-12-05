import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Badge, Collapsible, List, Segmented, Skeleton, Text, type FilterChipChoice, type ListItemData } from "@logicplanes/kaeso-ui";
import { formatDate, formatDuration, formatNumber, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { ClientGroupView, LogView } from "~/api/generated/types";
import { logSessionsQuery, type LogFilters } from "~/api/queries/logs";
import { shownCost } from "~/format/currency";
import { t } from "~/i18n";
import type { SearchPatch } from "~/search";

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
const LONGEST = 24;

/** A client's id as short as it stays recognizable: a UUID's first block, any other id cut at 24 characters. */
export function shortId(id: string): string {
  if (UUID.test(id)) return id.slice(0, 8);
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
  const agents = new Map(
    rows.flatMap(({ client_session: c }) => (c && c.id === session && c.agent_id ? [[c.agent_id, c.agent_type] as const] : [])),
  );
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

const ROWS = 3;
const LOADING: ListItemData[] = Array.from({ length: ROWS }, (_, i) => ({
  id: `loading-${i}`,
  textValue: "",
  title: <Skeleton shape="line" className="w-160 max-w-full" />,
  subtitle: <Skeleton shape="line" className="w-240 max-w-full" />,
  meta: <Skeleton shape="word" className="w-64" />,
}));

function totals(g: ClientGroupView): string {
  return t("logs.session.totals", "{requests, plural, one {# request} other {# requests}} · {tokens} tokens", {
    requests: g.requests,
    tokens: formatTokens(g.input_tokens + g.cache_read_tokens + g.cache_write_tokens + g.output_tokens),
  });
}

function cost(g: ClientGroupView): string {
  const { money, amount } = shownCost(g);
  return g.cost_unknown > 0 ? t("logs.session.costAtLeast", "At least {cost}", { cost: money.cost(amount) }) : money.cost(amount);
}

/**
 * One session of a client app such as Claude Code: what it took in all, and its requests by user prompt or by agent, each a
 * click away from its requests.
 */
export function SessionSummary({
  org,
  project,
  filters,
  onPick,
}: {
  org: string;
  project: string;
  filters: LogFilters;
  onPick: (pick: SessionPick) => void;
}) {
  const { client_prompt: _prompt, client_agent: _agent, client_request_class: _class, ...whole } = filters;
  const session = useQuery(logSessionsQuery(org, project, whole, "session"));
  const [by, setBy] = useState<By>("prompt");
  const groups = useQuery(logSessionsQuery(org, project, whole, by, "started"));
  const all = session.data?.[0];
  const label = t("logs.session.title", "Session {id}", { id: shortId(filters.client_session ?? "") });
  // The hint takes one short figure: a longer one runs over the title at phone width.
  const hint = all ? cost(all) : session.isPending ? <Skeleton shape="word" className="w-64" /> : undefined;
  const summary = all
    ? t("logs.session.summary", "{totals} over {duration}", {
        totals: totals(all),
        duration: formatDuration(Date.parse(all.last_at) - Date.parse(all.first_at)),
      })
    : undefined;
  let prompt = 0;
  const items: ListItemData[] = (groups.data ?? []).map((g, i) => {
    const title =
      by === "agent"
        ? agentLabel(g.id, g.agent_type)
        : g.id
          ? t("logs.session.promptNumber", "Prompt {n}", { n: formatNumber(++prompt) })
          : t("logs.session.noPrompt", "Without a prompt");
    const chosen = by === "agent" ? filters.client_agent === (g.id ?? undefined) && !!g.id : filters.client_prompt === g.id;
    const parent = by === "agent" && g.parent_agent_id ? groups.data?.find((p) => p.id === g.parent_agent_id) : undefined;
    const startedBy =
      by === "agent" && g.parent_agent_id
        ? [t("logs.session.startedBy", "Started by {agent}", { agent: agentLabel(g.parent_agent_id, parent?.agent_type) })]
        : [];
    return {
      id: String(i),
      textValue: title,
      title: (
        <span className="flex min-w-0 items-center gap-8">
          <Text truncate>{title}</Text>
          {chosen && <Badge>{t("logs.session.shown", "Shown")}</Badge>}
        </span>
      ),
      subtitle: [totals(g), formatDate(g.first_at, { time: true }), ...startedBy, ...[...g.request_classes].sort(byKind).map(requestClassLabel)].join(" · "),
      meta: cost(g),
    };
  });
  const pick = (g: ClientGroupView) => {
    if (by === "agent") onPick({ client_agent: g.id && filters.client_agent !== g.id ? g.id : undefined, client_prompt: undefined });
    else onPick({ client_prompt: g.id && filters.client_prompt !== g.id ? g.id : undefined, client_agent: undefined });
  };
  return (
    <Collapsible defaultOpen title={label} hint={hint}>
      <div className="flex flex-col gap-8">
        {summary ? (
          <Text as="p" variant="small" tone="secondary">
            {summary}
          </Text>
        ) : (
          session.isPending && <Skeleton shape="line" className="w-240 max-w-full" />
        )}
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
          <List
            aria-label={by === "agent" ? t("logs.session.byAgent", "By agent") : t("logs.session.byPrompt", "By prompt")}
            loading={groups.isPending}
            items={groups.isPending ? LOADING : items}
            empty={<Text tone="secondary">{t("logs.session.none", "No requests of this session in this range")}</Text>}
            {...(groups.data ? { onOpen: (item: ListItemData) => pick(groups.data[Number(item.id)] as ClientGroupView) } : {})}
          />
        )}
      </div>
    </Collapsible>
  );
}
