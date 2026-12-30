import { useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Button, Empty, Link, Segmented, Select, Skeleton, Text, icons } from "@logicplanes/kaeso-ui";
import { formatNumber, formatPercent, formatTokens } from "@logicplanes/kaeso-ui/format";
import { usageSpanQuery } from "~/api/queries/usage";
import { LOG_REACH, usageSplitQuery, type CountedBy, type SplitBy } from "~/api/queries/usage-split";
import { LoadFailed } from "~/features/org/load-failed";
import { moneyIn } from "~/format/currency";
import { fullDayLabel, utcDay } from "~/format/period";
import { presetDays } from "~/format/presets";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { useOrgMoney } from "~/kaeso/org-money";
import { PeriodPicker } from "~/kaeso/period-picker";
import { RatesNote } from "~/kaeso/rates-note";
import { Share } from "~/kaeso/share";
import { BoardFrame } from "~/kaeso/tiles/frame";
import { TilesHead } from "~/kaeso/tiles/head";
import { TilesStrip } from "~/kaeso/tiles/strip";
import { Tiles, TILES_REST, type TileGroup } from "~/kaeso/tiles/tiles";
import { projectPath } from "~/shell/pages";
import { useProjectRights } from "~/auth/rights";
import { useMinute } from "~/kaeso/use-minute";
import { sayPartIsMissing } from "~/shell/late";
import { useBar, usePhone } from "~/shell/use-phone";
import { COUNTED, ORG_SPLITS, PATHS, PROJECT_SPLITS, SMALL, type BoardSearch, type Only } from "./address";
import { requestsOf } from "./requests";
import { askOf, isLogged, offers, type Sight } from "./ask";
import { BoardFilters } from "./board-filters";
import { details } from "./board-says";
import { BoardTabs } from "./board-tabs";
import { useNames } from "./names";
import { SplitList, type SplitListProps } from "./split-list";
import { MEASURES, type Measure } from "./measures";
import { against, amount, course, daysShown, keyOf, OTHERS, nth, seenAt, together, tones, type SplitGroup } from "./split";
import { beforeName, changeText, everyName, measureName, splitName, stepNames } from "./words";

// A small window's bar has room for so many tabs in whole words; the others wait behind "More".
const TABS_IN_BAR = 3;

export interface UsageBoardProps extends Sight {
  org: string;
  project?: string | undefined;
  by: SplitBy;
  search: BoardSearch;
  /** The page that shows the calls of tools, where the person may open it. */
  tools?: string | undefined;
  /** The page's title row, given the tabs and the actions it holds. */
  header: (parts: { tabs: ReactNode; actions: ReactNode }) => ReactNode;
}

const writer = (measure: Measure, currency: string) => {
  const money = moneyIn(currency);
  return (v: number) => (measure === "cost" ? money.period(v.toFixed(8)) : measure === "tokens" ? formatTokens(Math.round(v)) : formatNumber(Math.round(v)));
};
const fieldsOf = (g: SplitGroup) => ("groups" in g ? [...(g.groups ?? []), ...(g.other ? [g.other] : [])] : []);
/** The address's own words, as an address writes them. */
const inAddress = ({ before: _, ...rest }: BoardSearch): Record<string, string> =>
  Object.fromEntries(
    Object.entries(rest)
      .filter(([, v]) => v !== undefined)
      .map(([k, v]) => [k, typeof v === "object" ? JSON.stringify(v) : String(v)]),
  );

/** Usage as a board: what it is split by as tiles, each cut into what it is made of, over the period step by step. */
export function UsageBoard({ org, project, by: asked, search, tools, header, ...sight }: UsageBoardProps) {
  const { showCost, seesLog } = sight;
  const navigate = useNavigate();
  const money = useOrgMoney(org);
  const bar = useBar();
  // A small window's bar has no room for words beside the tabs.
  const cramped = usePhone();
  const [pointed, setPointed] = useState<number | null>(null);
  const [small, setSmall] = useState<readonly string[]>([]);

  // A page left open goes on, into the next day too.
  useMinute();
  const span = useQuery(usageSpanQuery(org, project));
  const { from, to, period, by, usual, measure, reaches, choices, first, into, far, open, ask } = askOf(asked, search, project, sight, span.data?.first_day);
  const nameOf = useNames(org, project ?? (by === "project" ? open : undefined), project, by === "key" || into === "key" || !!search.only?.key);
  const logOf = project ?? search.only?.project ?? (by === "project" ? open : undefined);
  const logRights = useProjectRights(org, logOf ?? "");
  const splits = project ? PROJECT_SPLITS : ORG_SPLITS;
  const offered = (x: SplitBy) => offers(x, sight);
  const list = search.view === "list";
  const ready = period !== "all" || !span.isPending;
  const moving = ask.to >= utcDay(new Date()) && { refetchInterval: 60_000 };
  const asIs = useQuery({ ...usageSplitQuery(org, project, ask), ...moving, enabled: ready });
  // Hours are kept only since a later version of Kaeso; a day from before is still known as a whole.
  const noHours = asIs.data?.step === "hour" && !!asIs.data.counted_since && asIs.data.counted_since.slice(0, 10) > ask.from;
  const byDay = useQuery({ ...usageSplitQuery(org, project, { ...ask, step: "day" }), enabled: noHours });
  const answer = noHours ? byDay : asIs;
  const split = answer.data;
  const counted = split?.before_counted ?? "none";

  // Where a press leads.
  const base = project ? projectPath(org, project) : `/orgs/${org}`;
  const path = (x: SplitBy) => `${base}/analytics${x === usual ? "" : `/${PATHS[x]}`}`;
  const set = (next: BoardSearch) => void navigate({ to: ".", search: { ...search, ...next }, replace: true });
  const asList = () => set({ view: "list", ...(search.open === SMALL ? { open: undefined } : {}) });
  const go = (x: SplitBy) =>
    void navigate({ to: path(x), search: { ...search, open: undefined, into: undefined, at: undefined, ...(x === "error_kind" ? { metric: "errors" } : {}) } });

  // What the board shows: the whole period or a step of it, now or the time before.
  const { code } = money;
  const write = writer(measure, code);
  const held = split && search.at ? split.steps.indexOf(search.at) : -1;
  // What was pointed at may be beyond a shorter answer that came meanwhile.
  const at = split && pointed !== null && pointed < split.steps.length ? pointed : held >= 0 ? held : null;
  // A list stays as it is while the pointer crosses the bars over it: rows and columns that came and went would push it about.
  const fixed = list ? (held >= 0 ? held : null) : at;
  const before = !!search.before && counted !== "none";
  const running = !!split && !before && split.to >= utcDay(new Date());
  const stepsOf = (g: SplitGroup) => course(before ? g.steps_before : g.steps, measure);
  const value = (g: SplitGroup) => (at !== null ? nth(stepsOf(g), at) : amount(before ? g.before : g.sum, measure));
  const change = (g: SplitGroup): string | undefined => {
    const a = against(g, measure, counted);
    return a.kind === "new" ? t("kaeso.analytics.new", "new") : a.kind === "changed" ? changeText(a.ratio) : undefined;
  };

  // What the sum is of: everything, one open group, or the small ones together.
  const groups = split?.groups ?? [];
  const one = open ? groups.find((g) => g.key === open) : undefined;
  const few = open === SMALL ? groups.filter((g) => small.includes(keyOf(g))) : undefined;
  const whole = one ?? (few && split ? together(few, split.steps.length) : split?.total);
  const parts = one ? (one.groups ?? []) : (few ?? groups);
  const left = one ? one.other : few ? null : split?.other;
  const leftCount = one ? (one.groups_total ?? 0) - parts.length : (split?.groups_total ?? 0) - groups.length;
  const others =
    leftCount > 0
      ? t("kaeso.analytics.othersCount", "{count, plural, one {# other} other {# others}}", { count: leftCount })
      : t("kaeso.analytics.others", "Others");
  // Where the log doesn't reach, the sum is still said with the usual split.
  const partsBy = one ? into : far === by ? usual : by;
  const marked = split ? tones(one ? (one.groups ?? []) : split.groups.flatMap((g) => g.groups ?? []), one ?? split.total, measure, counted) : undefined;
  const fails = useQuery({
    ...usageSplitQuery(org, project, {
      from,
      to,
      step: "month",
      by: "error_kind",
      top: 2,
      top_by: "errors",
      only: { ...search.only, ...(one?.key && COUNTED.includes(by as CountedBy) ? { [by]: one.key } : {}) },
    }),
    enabled: measure === "errors" && by !== "error_kind" && reaches && seesLog && !few && (!one || COUNTED.includes(by as CountedBy)),
  });
  const kind = fails.data?.groups.find((g) => g.key)?.key ?? undefined;

  // The sentence beside the sum.
  const names = split ? stepNames(split, before ? split.steps_before : split.steps) : [];
  const bars = whole ? course(whole.steps, measure) : [];
  const barsBefore = whole ? course(whole.steps_before, measure) : [];
  const ago = split ? beforeName(split) : "";
  const leadsBack = (words: string) => (
    <Link href={`${path(by)}?${new URLSearchParams({ ...inAddress(search), ...(before ? {} : { before: "true" }) }).toString()}`}>{words}</Link>
  );
  const then = leadsBack(ago);
  const than = leadsBack(split ? beforeName(split, true) : "");
  const says = (): ReactNode => {
    if (!whole) return null;
    if (at !== null) return names[at]?.name;
    if (before) return tRich("kaeso.analytics.says.before", "As it was {ago}, back to {now}", { ago, now: leadsBack(t("kaeso.analytics.now", "now")) });
    const a = against(whole, measure, counted);
    if (a.kind === "changed") {
      const percent = formatPercent(Math.abs(a.ratio), 0);
      if (Math.abs(a.ratio) < 0.005) return tRich("kaeso.analytics.says.same", "As much as {before}", { before: than });
      return a.ratio > 0
        ? tRich("kaeso.analytics.says.more", "{percent} more than {before}", { percent, before: than })
        : tRich("kaeso.analytics.says.less", "{percent} less than {before}", { percent, before: than });
    }
    if (a.kind === "gone")
      return tRich("kaeso.analytics.says.gone", "Nothing now; it was {amount} {before}", { amount: write(amount(whole.before, measure)), before: then });
    if (a.kind === "new") return tRich("kaeso.analytics.says.none", "New; there was nothing {before}", { before: then });
    // Only what is over is compared: in a day's first hour nothing is.
    if (counted === "whole" && !whole.compared)
      return tRich("kaeso.analytics.says.early", "Too early to compare with {before}", {
        before: leadsBack(t("kaeso.analytics.before.lastWeek", "the week before")),
      });
    if (counted === "whole") return tRich("kaeso.analytics.says.same", "As much as {before}", { before: than });
    if (period === "all" && span.data?.first_day) return t("kaeso.analytics.says.since", "Since {date}", { date: fullDayLabel(span.data.first_day) });
    return t("kaeso.analytics.says.unknown", "Nothing before to compare with");
  };
  const detail = (): string[] => {
    if (!split || !whole) return [];
    if (at !== null) return counted === "none" ? [] : [`${before ? t("kaeso.analytics.now", "now") : ago} ${write(nth(before ? bars : barsBefore, at))}`];
    return before ? [] : details({ split, whole, parts, by: partsBy }, measure, { nameOf, write, money, running, kind });
  };

  // The controls over the board.
  const chosen = one ? into : by;
  const choice = one ? choices : splits;
  const kinds: SplitBy[] = measure === "errors" && chosen !== "error_kind" ? ["error_kind"] : [];
  const tabsShown = bar ? choice.first.slice(0, TABS_IN_BAR) : choice.first;
  const moreShown = [...kinds, ...choice.first.slice(tabsShown.length), ...choice.more, ...(chosen === "error_kind" ? [chosen] : [])].filter(offered);
  const tabs = (
    <BoardTabs
      within={!!one}
      chosen={few ? undefined : chosen}
      first={tabsShown}
      more={moreShown}
      tools={tools}
      onChoose={(x) => (one ? set({ into: x === first ? undefined : x }) : go(x))}
      back={open ? { label: everyName(by), go: () => set({ open: undefined, into: undefined }) } : undefined}
    />
  );
  // The figures are of what the board shows or the list is held at: a step, or the time before.
  const seen = (g: SplitGroup) => seenAt(g, fixed, before, running);
  const table: SplitListProps | undefined = whole && {
    groups: parts.map(seen),
    other: left ? { group: seen(left), label: others } : undefined,
    whole: seen(whole),
    by: partsBy,
    nameOf,
    measure,
    counted,
    money,
    showCost,
    timed: list && fixed === null && !before && reaches && seesLog && !isLogged(partsBy),
    reaches,
  };
  const days = split ? daysShown(split, fixed, before) : { from, to };
  // Only a project has a log, so a group leads to its requests where one stands on the way.
  const requests = (key?: string): string | undefined => {
    const only: { [K in SplitBy]?: string } = { ...search.only, ...(one && { [by]: keyOf(one) }), ...(key === undefined ? {} : { [partsBy]: key }) };
    const where = project ?? only.project;
    if (!seesLog || (where === logOf && !logRights.has("logs.metadata.view"))) return undefined;
    // A project that is gone has no log to open.
    const filters = where && (project || nameOf("project", where).mark) ? requestsOf(only) : undefined;
    if (!where || !filters) return undefined;
    return `${projectPath(org, where)}/logs?${new URLSearchParams({ ...days, utc: "true", ...filters, ...(measure === "errors" ? { failed: "true" } : {}) }).toString()}`;
  };
  const all = one?.key ? requests() : undefined;
  const actions = (
    <>
      <Button
        size="sm"
        variant="quiet"
        icon={list ? icons.board : icons.list}
        aria-label={list ? t("kaeso.analytics.asTiles", "View as tiles") : t("kaeso.analytics.asList", "View as list")}
        onClick={() => (list ? set({ view: undefined }) : asList())}
      />
      {all && <Button size="sm" variant="quiet" icon={icons.requestLog} aria-label={t("kaeso.analytics.allRequests", "All requests")} href={all} />}
      <Share quiet org={org} target={{ kind: "analytics", ...(project ? { project } : {}), from, to, costs: showCost }} />
      {!bar && (
        <Button
          size="sm"
          {...(cramped
            ? { variant: "quiet" as const, icon: icons.download, "aria-label": t("kaeso.analytics.export", "Export") }
            : { leadingIcon: icons.download, children: t("kaeso.analytics.export", "Export") })}
          disabled={!table || !parts.length || !!far}
          onClick={() =>
            table && void import("./board-csv").then((m) => m.saveBoard(`kaeso-${PATHS[partsBy]}-${days.from}-${days.to}.csv`, table), sayPartIsMissing)
          }
        />
      )}
    </>
  );
  const measures = MEASURES.filter((m) => m !== "cost" || showCost).map((m) => ({ value: m, label: measureName(m) }));
  // The kinds of failure count failures only: another measure leads back to the usual split.
  const measured = (m: Measure) =>
    by === "error_kind" && m !== "errors" ? void navigate({ to: path(usual), search: { ...search, metric: m } }) : set({ metric: m });
  const narrow = (x: CountedBy, to_: string | undefined) => {
    const { [x]: _, ...rest } = search.only ?? {};
    const next: Only = to_ ? { ...rest, [x]: to_ } : rest;
    set({ only: Object.keys(next).length ? next : undefined, open: undefined, into: undefined });
  };
  const controls = (
    <BoardFilters
      org={org}
      project={project}
      from={from}
      to={to}
      by={COUNTED.filter((x) => offered(x) && (project ? x !== "project" : x !== "key" && x !== "source"))}
      only={search.only ?? {}}
      nameOf={nameOf}
      onChange={narrow}
    >
      {bar ? (
        <Select
          size="sm"
          aria-label={t("kaeso.analytics.measure", "Measure")}
          value={measure}
          onValueChange={(v) => v && measured(v as Measure)}
          options={measures}
        />
      ) : (
        <Segmented
          size="sm"
          aria-label={t("kaeso.analytics.measure", "Measure")}
          value={measure}
          onValueChange={(v) => measured(v as Measure)}
          options={measures}
        />
      )}
      <PeriodPicker
        from={from}
        to={to}
        period={period}
        days={(id) => presetDays(id, new Date(), span.data?.first_day)}
        onChange={(next) => set({ ...next, at: undefined })}
      />
    </BoardFilters>
  );

  const toRequests = (key: string) => {
    const href = requests(key);
    if (href) void navigate({ to: href });
  };
  const leads = !!one && parts.some((g) => g.key && requests(g.key));

  const tiles: TileGroup[] = far
    ? []
    : [...groups, ...(split?.other ? [split.other] : [])].map((g) => ({
        id: g === split?.other ? OTHERS : keyOf(g),
        ...(g === split?.other ? { label: others } : nameOf(by, keyOf(g), g.name)),
        still: !g.key,
        course: stepsOf(g),
        value: amount(before ? g.before : g.sum, measure),
        now: value(g),
        change: before ? undefined : change(g),
        fields: fieldsOf(g).map((part) => ({
          id: part.key ?? OTHERS,
          still: !part.key || (g === one && !requests(part.key)),
          ...(part.key == null ? { label: t("kaeso.analytics.others", "Others") } : nameOf(into, part.key, part.name)),
          value: amount(before ? part.before : part.sum, measure),
          now: value(part),
          change: before ? undefined : change(part),
          tone: before ? undefined : marked?.get(part),
          course: stepsOf(part),
        })),
      }));

  // A log that is kept for less than the period sums up less than the period.
  const since =
    split?.counted_since && [by, into].some(isLogged) && split.counted_since.slice(0, 10) > split.from ? split.counted_since.slice(0, 10) : undefined;
  const failed = answer.isError && !split;
  // Of what the page speaks of: this period, or the time before.
  const spoken = before ? whole?.before : whole?.sum;
  const nothing = !!split && amount(spoken, measure === "errors" ? "errors" : "requests") <= 0;
  const answered = measure === "errors" && amount(spoken, "requests") > 0;
  // There were requests, only none that has this figure: a board of nothing would say less than a sentence.
  const none = !!split && !nothing && !list && amount(spoken, measure) <= 0;
  const strip = split && !nothing && !none && (
    <TilesStrip
      aria-label={t("kaeso.analytics.point", "Point in time")}
      steps={names.map((step, i) => ({
        ...step,
        value: nth(before ? barsBefore : bars, i),
        before: nth(before ? bars : barsBefore, i),
        partial: (i === 0 && split.first_partial) || (i === names.length - 1 && (running || split.last_partial)),
      }))}
      formatValue={write}
      held={held >= 0 ? held : null}
      onPoint={setPointed}
      onHold={(i) => set({ at: i === null ? undefined : split.steps[i] })}
      worse={measure === "errors"}
    />
  );
  // Over a list and on a phone the period stands under the head, or what follows would push it out of sight.
  const stripFirst = bar || list;
  return (
    <>
      {header({ tabs, actions })}
      <BoardFrame>
        {(whole || !failed) && <TilesHead figure={whole && write(value(whole))} says={says()} detail={detail()} controls={controls} />}
        {stripFirst && strip}
        {failed ? (
          <LoadFailed title={t("kaeso.analytics.failed", "The usage couldn't load")} query={answer} />
        ) : !split ? (
          <Skeleton shape="chart" className="flex-1" />
        ) : far ? (
          <Empty
            title={t("kaeso.analytics.far", "{split} can be shown for up to {days} days", { split: splitName(far), days: LOG_REACH })}
            description={t("kaeso.analytics.farHint", "They are read from the request log, which isn't kept for longer.")}
            actions={
              <Button size="sm" onClick={() => set({ period: "90d", from: undefined, to: undefined, at: undefined })}>
                {t("kaeso.analytics.farAction", "Show the last 90 days")}
              </Button>
            }
          />
        ) : nothing ? (
          <Empty
            title={answered ? t("kaeso.analytics.noFailures", "No failures in this period") : t("kaeso.analytics.nothing", "Nothing in this period")}
            description={
              answered
                ? t("kaeso.analytics.noFailuresHint", "Every request was answered.")
                : t("kaeso.analytics.nothingHint", "Choose a longer period to see more.")
            }
          />
        ) : none ? (
          <Empty
            title={
              measure !== "cost"
                ? t("kaeso.analytics.noTokens", "No tokens in this period")
                : !before && whole?.unpriced
                  ? t("kaeso.analytics.noKnownCost", "No price is known for these requests")
                  : t("kaeso.analytics.noCost", "No cost in this period")
            }
            description={t("kaeso.analytics.noCostHint", "{count, plural, one {# request} other {# requests}} came through.", {
              count: amount(spoken, "requests"),
            })}
            actions={
              <Button size="sm" onClick={() => set({ metric: "requests" })}>
                {t("kaeso.analytics.showRequests", "Show requests")}
              </Button>
            }
          />
        ) : list && table ? (
          <div className="flex flex-col gap-12">
            <SplitList
              {...table}
              onOpen={one ? (leads ? toRequests : undefined) : (key) => set({ open: key })}
              opens={one ? (key) => !!requests(key) : undefined}
            />
            {showCost && <RatesNote money={money} from={from} />}
          </div>
        ) : (
          <Tiles
            className="flex-1"
            aria-label={t("kaeso.analytics.board", "{measure} by {split}", { measure: measureName(measure), split: splitName(by) })}
            tiles={tiles}
            formatValue={write}
            open={open === SMALL ? TILES_REST : (open ?? null)}
            onOpen={(id) => set({ open: id === TILES_REST ? SMALL : id })}
            onAll={asList}
            onFold={setSmall}
            {...(leads ? { onOpenField: (_tile: string, field: string) => toRequests(field) } : {})}
            at={at}
            running={running}
            worse={measure === "errors"}
          />
        )}
        {!stripFirst && strip}
        {since && (
          <Text as="p" variant="small" tone="secondary">
            {t("kaeso.analytics.logSince", "Since {date}, as far back as the request log goes", { date: fullDayLabel(since) })}
          </Text>
        )}
      </BoardFrame>
    </>
  );
}
