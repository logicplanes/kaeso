import type { QueryClient } from "@tanstack/react-query";
import { usageSpanQuery } from "~/api/queries/usage";
import { LOG_REACH, LOGGED, usageSplitQuery, type CountedBy, type LoggedBy, type SplitAsk, type SplitBy } from "~/api/queries/usage-split";
import { loadedProjectRights } from "~/auth/rights";
import { loadedOrgRights, sessionQuery } from "~/auth/session";
import { daysBetween, shiftDay } from "~/format/period";
import { resolvePeriod } from "~/format/presets";
import { today } from "~/format/zone";
import { COUNTED, ORG_SPLITS, PROJECT_SPLITS, SMALL, usualOf, type BoardSearch } from "./address";
import { intoOf } from "./into";
import type { Measure } from "./measures";

// What fits a board, both levels; the answer folds the rest into `other`.
const TILES = 20;
const FIELDS = 8;
// Of one group alone the answer has room for more of its parts.
const ROWS = 12;
const WEEKS_FROM = 93;
const MONTHS_FROM = 549;
// How far back hours are kept, a day less than the gateway keeps them, and what is only counted by day.
const HOURS_REACH = 94;
const BY_DAY: readonly SplitBy[] = ["route", "billed_to"];

export interface Sight {
  showCost: boolean;
  /** Whether the person may see which sources report usage. */
  seesSources: boolean;
  /** Whether requests are logged and the person may read what is logged of them. */
  seesLog: boolean;
}

export const isLogged = (by: SplitBy): by is LoggedBy => LOGGED.some((x) => x === by);
export const offers = (by: SplitBy, { seesSources, seesLog }: Sight): boolean => (by === "source" ? seesSources : !isLogged(by) || seesLog);
const stepOf = (days: number, hours: boolean): SplitAsk["step"] =>
  days === 1 && hours ? "hour" : days < WEEKS_FROM ? "day" : days < MONTHS_FROM ? "week" : "month";

/** What a board's address asks the gateway for, as far as the person may see it. */
export function askOf(asked: SplitBy, search: BoardSearch, project: string | undefined, sight: Sight, firstDay: string | null | undefined) {
  const usual: SplitBy = usualOf(project ? PROJECT_SPLITS : ORG_SPLITS);
  const by = offers(asked, sight) ? asked : usual;
  const wanted: Measure = search.metric && (search.metric !== "cost" || sight.showCost) ? search.metric : sight.showCost ? "cost" : "requests";
  const measure: Measure = by === "error_kind" ? "errors" : wanted;
  const span = resolvePeriod(search, firstDay);
  const { from, to } = span;
  const days = daysBetween(from, to).length;
  const reaches = days <= LOG_REACH;
  const choices = intoOf(by, project);
  const first = usualOf(choices);
  const into =
    search.open &&
    search.into &&
    [...choices.first, ...choices.more, ...(measure === "errors" ? ["error_kind" as const] : [])].includes(search.into) &&
    offers(search.into, sight)
      ? search.into
      : first;
  // The log doesn't reach as far as the usage does: over a longer period the sum stands, and the board says so.
  const far = reaches ? undefined : [by, into].find(isLogged);
  const list = search.view === "list";
  // Which ones are small is known only where tiles are drawn; a list has them all.
  const open = list && search.open === SMALL ? undefined : search.open;
  const alone = list && open && COUNTED.includes(by as CountedBy) ? { [by]: open } : undefined;
  const hours =
    from >= shiftDay(today(), -HOURS_REACH) &&
    ![by, ...(list && !open ? [] : [into]), ...Object.keys(search.only ?? {})].some((x) => BY_DAY.includes(x as SplitBy));
  const ask: SplitAsk = {
    from,
    to,
    step: stepOf(days, hours),
    by: far === by ? usual : by,
    ...(far || (list && !open) ? {} : { then: into, then_top: alone ? ROWS : FIELDS }),
    top: alone ? 1 : TILES,
    top_by: measure,
    ...(list && reaches && sight.seesLog && !isLogged(by) ? { times: true as const } : {}),
    ...(search.only || alone ? { only: { ...search.only, ...alone } } : {}),
  };
  return { ...span, by, usual, measure, reaches, choices, first, into, far, open, ask };
}

/** Asks for the board of an address before its page is drawn. */
export async function prefetchBoard(
  client: QueryClient,
  { org, project }: { org: string; project?: string | undefined },
  by: SplitBy,
  search: BoardSearch,
): Promise<void> {
  const session = client.getQueryData(sessionQuery.queryKey);
  const orgRights = loadedOrgRights(client, org);
  if (!session || (!project && !orgRights.has("usage.org.view"))) return;
  const rights = project ? loadedProjectRights(client, org, project) : orgRights;
  const sight: Sight = project
    ? { showCost: rights.has("costs.view"), seesSources: rights.has("sources.view"), seesLog: session.request_logs && rights.has("logs.metadata.view") }
    : { showCost: rights.has("costs.org.view"), seesSources: true, seesLog: session.request_logs };
  const span = search.period === "all" ? await client.ensureQueryData(usageSpanQuery(org, project)).catch(() => undefined) : undefined;
  if (search.period === "all" && !span) return;
  await client.prefetchQuery(usageSplitQuery(org, project, askOf(by, search, project, sight, span?.first_day).ask));
}
