import { type FilterChipChoice } from "@logicplanes/kaeso-ui";
import type { LogView } from "~/api/generated/types";
import { locale, t } from "~/i18n";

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
export function byKind(a: string, b: string): number {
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
