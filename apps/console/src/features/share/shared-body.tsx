import { useEffect, useRef, useState, type ReactNode } from "react";
import { Avatar, Button, Icon, Link, Menu, ProviderBadge, Segmented, Select, SourceBadge, SWATCHES, Tabs, Text, icons } from "@logicplanes/kaeso-ui";
import { dateFormatter, formatDate } from "@logicplanes/kaeso-ui/format";
import { useMediaQuery, usePrinting } from "@logicplanes/kaeso-ui/utils";
import type { SharedView } from "~/api/generated/types";
import { clientKind } from "~/format/clients";
import { moneyIn } from "~/format/currency";
import { locale, t } from "~/i18n";
import type { Measure } from "~/kaeso/analytics/measures";
import { amount, course, together } from "~/kaeso/analytics/split";
import { measureName } from "~/kaeso/analytics/words";
import { formatShare } from "~/kaeso/overview/metrics";
import { colorsOf, useRoom } from "~/kaeso/tiles/drawing";
import { TilesHead } from "~/kaeso/tiles/head";
import { TilesStrip } from "~/kaeso/tiles/strip";
import { Tiles, TILES_REST } from "~/kaeso/tiles/tiles";
import { knownZone } from "~/format/zone";
import { OtherDays } from "~/kaeso/analytics/other-days";
import { BudgetKey, SharedBudgets } from "./shared-budgets";
import {
  capital,
  changeSentence,
  cutsOf,
  groupLabel,
  innerOf,
  measureSentence,
  measuresOf,
  noneSentence,
  stripOf,
  tilesOf,
  wholeOf,
  writer,
  type Cut,
  type Group,
} from "./shared-board";
import { breakdownTitle, countedAt, periodShort, periodWords, providerNames } from "./shared-view";

/** Where the page stands: in a window, on paper, or small in the window that shares it, which is always laid out wide. */
export type Stage = "screen" | "paper" | "miniature";
type Width = "tiny" | "phone" | "small" | "middle" | "wide";

function useWidth(stage: Stage): Width {
  const tiny = useMediaQuery("(max-width: 359px)");
  const phone = useMediaQuery("(max-width: 759px)");
  const small = useMediaQuery("(max-width: 899px)");
  const middle = useMediaQuery("(max-width: 1099px)");
  if (stage !== "screen") return "wide";
  return tiny ? "tiny" : phone ? "phone" : small ? "small" : middle ? "middle" : "wide";
}

/** What somebody chose on the page; paper shows the same, so it lives above both. */
function useChoices() {
  const [measure, setMeasure] = useState<Measure | null>(null);
  const [by, setBy] = useState<string | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const [folded, setFolded] = useState<readonly string[]>([]);
  const [table, setTable] = useState(false);
  return { measure, setMeasure, by, setBy, open, setOpen, folded, setFolded, table, setTable };
}
type Choices = ReturnType<typeof useChoices>;

interface Frame {
  v: SharedView;
  picture?: string | undefined;
  actions?: ReactNode;
  stage: Stage;
}

/**
 * What a shared link's page shows. The window that makes a link draws the same component small, so what somebody sees there is
 * what the other person gets.
 */
export function SharedBody({ stage = "screen", ...frame }: Omit<Frame, "stage"> & { stage?: Stage }) {
  const choices = useChoices();
  const printing = usePrinting() && stage === "screen";
  return (
    <>
      <View {...frame} stage={stage} choices={choices} />
      {/* Beside the page, which stays as it is behind the browser's window for printing. */}
      {printing && <View {...frame} stage="paper" choices={choices} />}
    </>
  );
}

function View({ choices, ...frame }: Frame & { choices: Choices }) {
  const { v, stage } = frame;
  if (v.kind === "budget")
    return (
      <Page {...frame} legend={<BudgetKey v={v} />}>
        <SharedBudgets v={v} zone={stage === "paper" ? knownZone(v.time_zone) : undefined} />
      </Page>
    );
  if (v.days.every((r) => !r.requests))
    return (
      <Page {...frame}>
        <Empty>
          <Text as="p" variant="title">
            {t("kaeso.share.nothingYet", "Nothing was used in this period.")}
          </Text>
          <Text as="p" tone="secondary">
            {periodWords(v)}
          </Text>
        </Empty>
      </Page>
    );
  return <Usage {...frame} choices={choices} />;
}

const Empty = ({ children }: { children: ReactNode }) => <div className="shared-stage shared-empty">{children}</div>;

// What the title may leave out: the project or the member the numbers are about, and the organization a member's page is from.
const about = (v: SharedView) => [v.project, v.member, v.organization].filter((name) => name && !v.title.includes(name)).join(" · ");

const CLOCK = { hour: "2-digit", minute: "2-digit", hourCycle: "h23" } as const;

/** When the numbers were counted: on the reader's own clock, and on paper, which has no reader yet, on the install's. */
function counted(v: SharedView, paper: boolean): string {
  const at = countedAt(v);
  if (paper)
    return t("kaeso.share.countedOnPaper", "Counted on {when}", {
      when: dateFormatter({ day: "numeric", month: "long", year: "numeric", ...CLOCK, timeZone: knownZone(v.time_zone), timeZoneName: "short" }, locale())(at),
    });
  if (v.live) return t("kaeso.share.upToDate", "Up to date, {time}", { time: dateFormatter(CLOCK, locale())(at) });
  return t("kaeso.share.counted", "Counted {when}", { when: formatDate(at, { time: true }) });
}

// From here on a title leaves the tabs too little room beside it.
const LONG_TITLE = 44;

function Page({
  v,
  picture,
  actions,
  stage,
  tabs,
  controls,
  legend,
  children,
}: Frame & { tabs?: ReactNode; controls?: ReactNode; legend?: ReactNode; children: ReactNode }) {
  const width = useWidth(stage);
  const phone = width === "phone" || width === "tiny";
  const paper = stage === "paper";
  const more = about(v);
  const beside = width === "wide" && v.title.length + more.length <= LONG_TITLE;
  const when = (
    <Text variant="small" tone="secondary" className="shared-whole">
      {counted(v, paper)}
    </Text>
  );
  return (
    <div className="shared-page" data-stage={stage} data-width={width}>
      <header className="shared-top">
        {v.organization && (
          <Avatar kind="org" size={phone ? 28 : 32} name={v.organization} decorative {...(picture && v.organization_picture ? { src: picture } : {})} />
        )}
        <div className="shared-title">
          <h1>{v.title}</h1>
          {more && (
            <Text variant={phone ? "small" : "body"} tone="secondary" truncate className="min-w-0">
              {more}
            </Text>
          )}
        </div>
        {beside && !paper && tabs}
        <span className="flex-1" />
        {!phone && !paper && when}
        {actions && !paper && <div className="flex shrink-0 items-center gap-4">{actions}</div>}
      </header>
      {!paper && (!beside || width !== "wide") && (tabs || (!phone && width !== "wide" && controls)) && (
        <div className="shared-second">
          {tabs}
          <span className="flex-1" />
          {!phone && width !== "wide" && controls}
        </div>
      )}
      {children}
      <footer className="shared-foot">
        {!phone && legend}
        <span className="flex-1" />
        {(phone || paper) && when}
        {v.expires_at && !paper && (
          <Text variant="small" tone="secondary">
            {t("kaeso.share.viewUntil", "You can view this page until {date}.", { date: formatDate(v.expires_at) })}
          </Text>
        )}
        {v.made_with_kaeso && (
          <Text variant="small" tone="secondary">
            {paper ? (
              t("kaeso.share.madeWith", "Made with Kaeso")
            ) : (
              <Link href="https://kaeso.app" variant="action" target="_blank" rel="noopener noreferrer">
                {t("kaeso.share.madeWith", "Made with Kaeso")}
              </Link>
            )}
          </Text>
        )}
      </footer>
    </div>
  );
}

// Each by its name: `icons[by]` would load every icon there is.
const ICONS = { project: icons.project, member: icons.member, key: icons.key };

/** A group's own mark; one that is hidden has the same as every other, for a letter or a colour would give it away. */
function Mark({ by, g, providers }: { by: string; g: Group; providers: Map<string, string> }) {
  const key = g.key ?? "";
  if (g.rest) return null;
  if (by === "client") return <SourceBadge kind={clientKind(key)} size="sm" decorative />;
  if (by === "provider") return <ProviderBadge provider={key} name={g.name ?? key} size="sm" decorative />;
  if (by === "model") {
    const provider = key.slice(0, key.indexOf("/"));
    return <ProviderBadge provider={provider} name={providers.get(provider) ?? provider} model={key.slice(provider.length + 1)} size="sm" decorative />;
  }
  if (g.name && !g.key && by !== "key") {
    const color = by === "project" && g.swatch != null ? SWATCHES[g.swatch] : undefined;
    return <Avatar {...(by === "project" ? { kind: "org" } : {})} name={g.name} size={20} decorative {...(color ? { color } : {})} />;
  }
  return (
    <span className="shared-mark">
      <Icon icon={ICONS[by as keyof typeof ICONS]} size="sm" />
    </span>
  );
}

/** Which tile has the board: one of the cut's, or all that are too small to stand beside the others. */
function opened(cut: Cut | undefined, { open, folded }: Choices, measure: Measure): { one?: Group; few?: Group[] } {
  if (!cut || open === null) return {};
  if (open === TILES_REST) {
    const few = cut.groups.filter((g) => folded.includes(g.id));
    return few.length > 0 ? { few } : {};
  }
  const one = cut.groups.find((g) => g.id === open && amount(g.sum, measure) > 0);
  return one ? { one } : {};
}

function Usage({ choices, ...frame }: Frame & { choices: Choices }) {
  const { v, stage } = frame;
  const width = useWidth(stage);
  const phone = width === "phone" || width === "tiny";
  const paper = stage === "paper";
  const money = moneyIn(v.currency);
  const cuts = cutsOf(v);
  const whole = wholeOf(v);
  const measures = measuresOf(v);
  // Until somebody chooses, what the link asks for: in the window that shares it, that changes with each switch.
  const measure = measures.find((m) => m === (choices.measure ?? v.metric)) ?? (measures[0] as Measure);
  const cut = cuts.find((c) => c.by === choices.by) ?? cuts[0];
  const { one, few } = opened(cut, choices, measure);
  const table = choices.table && !paper;
  const [pointed, setPointed] = useState<number | null>(null);
  const [held, setHeld] = useState<number | null>(null);
  const providers = providerNames(v);
  const write = writer(measure, money);
  const mark = (of: string, g: Group) => <Mark by={of} g={g} providers={providers} />;

  const shown = one ?? (few ? together(few, whole.steps.length) : whole.total);
  const steps = stripOf(shown, whole, measure);
  const at = paper ? null : (pointed ?? held);
  const step = at === null ? undefined : steps[at];
  const inner = cut && one && one.groups.length > 0 ? { by: innerOf(cut.by), steps: true, groups: one.groups } : undefined;
  const listed = cut && (inner ?? { ...cut, groups: one ? [one] : (few ?? cut.groups) });
  const board = cut && tilesOf(cut, whole, measure, step ? at : null, mark, one);
  const nothing = amount(whole.total.sum, measure) <= 0;

  const changed = changeSentence(shown, whole, measure, one ? inner : few ? undefined : cuts.find((c) => c.by === "project"));
  const what = measureSentence(measure, shown.sum.requests);
  const then = step?.before === undefined ? "" : t("kaeso.share.thenValue", "{ago}: {value}", { ago: capital(whole.ago), value: write(step.before) });
  const only = cut && !cut.steps ? t("kaeso.share.wholeOnly", "{what} are shown for the whole period", { what: breakdownTitle(cut.by) }) : "";
  const says = step ? step.name : (changed ?? what);
  const why = step ? [then, only].filter(Boolean).join(" · ") : changed ? what : "";

  const { open, setOpen } = choices;
  const back = () => setOpen(null);
  // What was pressed leaves as a tile opens or closes, so the focus goes to what stands in its place.
  const way = useRef<HTMLDivElement>(null);
  const before = useRef(open);
  useEffect(() => {
    if (before.current !== open && document.activeElement === document.body)
      way.current?.querySelector<HTMLElement>('button[data-back], [role="tab"][aria-selected="true"]')?.focus({ preventScroll: true });
    before.current = open;
  }, [open]);
  const choose = (next: string) => {
    choices.setBy(next);
    back();
  };
  useEffect(() => {
    if (stage !== "screen" || (open === null && held === null)) return;
    const onKey = (e: KeyboardEvent) => {
      // A menu or a list of choices that is open closes first.
      if (e.key !== "Escape" || document.querySelector('[role="menu"], [role="listbox"]')) return;
      if (held === null) setOpen(null);
      setHeld(null);
      setPointed(null);
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [stage, open, held, setOpen]);

  const room = width === "tiny" ? 2 : phone || width === "small" ? 3 : cuts.length;
  const usual = cuts.slice(0, room);
  // One from behind "More" takes the last place, so there are never more words than fit.
  const stand = cut && !usual.includes(cut) ? [...usual.slice(0, -1), cut] : usual;
  const rest = cuts.filter((c) => !stand.includes(c));
  const tabs = cut && (
    <div ref={way} className="flex shrink-0 items-center gap-8">
      {one || few ? (
        <Button data-back="" size="sm" leadingIcon={icons.chevronLeft} onClick={back}>
          {allOf(cut.by)}
        </Button>
      ) : (
        <>
          <Tabs variant="pill" value={cut.by} onValueChange={(x) => choose(String(x))}>
            <Tabs.List aria-label={t("kaeso.share.breakdowns", "Where it went")}>
              {stand.map((c) => (
                <Tabs.Tab key={c.by} value={c.by}>
                  {breakdownTitle(c.by)}
                </Tabs.Tab>
              ))}
            </Tabs.List>
          </Tabs>
          {rest.length > 0 && (
            <Menu>
              <Menu.Trigger>
                <Button size="sm" variant="quiet" trailingIcon={icons.chevronDown}>
                  {t("kaeso.share.moreParts", "More")}
                </Button>
              </Menu.Trigger>
              <Menu.Content>
                {rest.map((c) => (
                  <Menu.Item key={c.by} onClick={() => choose(c.by)}>
                    {breakdownTitle(c.by)}
                  </Menu.Item>
                ))}
              </Menu.Content>
            </Menu>
          )}
        </>
      )}
    </div>
  );
  const choice = {
    size: "sm" as const,
    "aria-label": t("kaeso.share.metric", "Metric to chart"),
    value: measure,
    onValueChange: (m: string) => choices.setMeasure(m as Measure),
    options: measures.map((m) => ({ value: m, label: measureName(m) })),
  };
  const period = phone || width === "small" ? periodShort(v) : periodWords(v);
  const controls = !paper && (
    <div className="shared-controls">
      {width === "wide" ? (
        <Segmented {...choice} />
      ) : (
        <span className="shrink-0">
          <Select {...choice} />
        </span>
      )}
      <Text variant="small" tone="secondary" className="shared-whole">
        {period}
      </Text>
      {phone && <span className="flex-1" />}
      {cut && stage === "screen" && (
        <Button
          size="sm"
          variant="quiet"
          icon={table ? icons.board : icons.list}
          aria-label={table ? t("kaeso.share.viewBoard", "View as tiles") : t("kaeso.home.viewTable", "View as table")}
          onClick={() => choices.setTable(!table)}
        />
      )}
    </div>
  );
  const [bars, { width: across }] = useRoom<HTMLDivElement>();
  const strip = !nothing && steps.length > 0 && (
    <div ref={bars} className="shared-strip">
      <TilesStrip
        aria-label={t("kaeso.share.courseOf", "Over the period")}
        steps={steps}
        formatValue={write}
        held={held}
        onPoint={setPointed}
        onHold={setHeld}
        worse={measure === "errors"}
      />
      {whole.days && <OtherDays {...whole.days} />}
    </div>
  );
  const legend = (
    <Key
      leads={!step && !table && !nothing && !!board?.leads}
      worse={measure === "errors"}
      // Where the bars stand closer, they have no room for the marks (tiles-strip.tsx).
      before={!nothing && steps.some((s) => s.before) && across / steps.length > MARKS_FROM ? capital(whole.ago) : null}
    />
  );
  return (
    <Page {...frame} tabs={tabs} controls={controls} legend={legend}>
      <div className="shared-head">
        <TilesHead
          figure={write(step ? step.value : amount(shown.sum, measure))}
          says={says}
          detail={[[why, paper && periodWords(v)].filter(Boolean).join(" · ")]}
          controls={width === "wide" || phone ? controls : undefined}
        />
      </div>
      {(phone || table) && (
        <div className="shared-over">
          {strip}
          {phone && legend}
        </div>
      )}
      {nothing ? (
        <Empty>
          <Text as="p" variant="title">
            {noneSentence(measure, whole.total.sum, v.unpriced)}
          </Text>
        </Empty>
      ) : (
        cut &&
        board &&
        listed &&
        (table ? (
          <div className="shared-stage">
            <Rows cut={listed} at={step && listed.steps ? at : null} v={v} measure={measure} mark={mark} brief={phone} />
          </div>
        ) : (
          <Tiles
            aria-label={breakdownTitle(cut.by)}
            className="shared-stage"
            tiles={board.tiles}
            formatValue={write}
            open={one ? one.id : few ? TILES_REST : null}
            onOpen={paper ? undefined : setOpen}
            onFold={paper ? undefined : choices.setFolded}
            at={step ? at : null}
            running={whole.running}
            worse={measure === "errors"}
          />
        ))
      )}
      {!phone && !table && strip}
      {paper && <Papers cuts={cuts} v={v} measure={measure} mark={mark} />}
    </Page>
  );
}

// From which width on a step has its mark of the time before.
const MARKS_FROM = 7;

/** The way back from one group to all of them. */
const allOf = (by: string) =>
  t(
    "kaeso.share.allOf",
    "{by, select, project {All projects} model {All models} member {All members} key {All keys} provider {All providers} other {All apps}}",
    { by },
  );

/** What the colours mean, for somebody who sees them for the first time. */
function Key({ leads, worse, before }: { leads: boolean; worse: boolean; before: string | null }) {
  if (!leads && !before) return null;
  return (
    <div className="shared-key">
      {leads && (
        <span>
          <i aria-hidden className={`shared-lead ${colorsOf(worse)}`} />
          {worse ? t("kaeso.share.failedMore", "Failed much more") : t("kaeso.share.grewMost", "Grew the most")}
        </span>
      )}
      {before && (
        <span>
          <i aria-hidden className="shared-mark-before" />
          {before}
        </span>
      )}
    </div>
  );
}

interface RowsProps {
  v: SharedView;
  measure: Measure;
  mark: (by: string, g: Group) => ReactNode;
}

/** Every group with its figures: on the screen as another view of the board, on paper under it, where nothing opens. */
function Rows({ cut, at = null, v, measure, mark, brief }: RowsProps & { cut: Cut; at?: number | null; brief?: boolean }) {
  const money = moneyIn(v.currency);
  const value = (g: Group, m: Measure) => (at === null ? amount(g.sum, m) : Number(course(g.steps, m)[at]));
  const all = cut.groups.filter((g) => g.sum.requests > 0);
  const sum = all.reduce((a, g) => a + value(g, measure), 0);
  const shown: Measure[] = brief ? ["requests", measure === "requests" ? "tokens" : measure] : measuresOf(v);
  const ranked = [...all].sort((a, b) => Number(!!a.rest) - Number(!!b.rest) || value(b, measure) - value(a, measure));
  return (
    <table className="shared-rows">
      <thead>
        <tr>
          <th scope="col">{breakdownTitle(cut.by)}</th>
          <th scope="col">{t("kaeso.analytics.share", "Share")}</th>
          {shown.map((m) => (
            <th key={m} scope="col">
              {measureName(m)}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        {ranked.map((g) => (
          <tr key={g.id}>
            <th scope="row">
              <span className="flex min-w-0 items-center gap-8">
                <span className="flex w-20 shrink-0 justify-center">{mark(cut.by, g)}</span>
                <span className="min-w-0 truncate">{groupLabel(cut.by, g)}</span>
              </span>
            </th>
            <td>{sum > 0 ? formatShare(value(g, measure) / sum) : "–"}</td>
            {shown.map((m) => (
              <td key={m}>{writer(m, money)(value(g, m))}</td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** The tables of a sheet in two columns, each put where the sheet is still shorter, so neither runs on alone. */
function Papers({ cuts, ...rest }: RowsProps & { cuts: Cut[] }) {
  const left: Cut[] = [];
  const right: Cut[] = [];
  const long = (column: Cut[]) => column.reduce((a, c) => a + c.groups.length + 2, 0);
  for (const cut of cuts) (long(right) < long(left) ? right : left).push(cut);
  return (
    <div className="shared-papers">
      {[left, right]
        .filter((c) => c.length > 0)
        .map((c, i) => (
          <div key={i}>
            {c.map((cut) => (
              <Rows key={cut.by} cut={cut} {...rest} brief />
            ))}
          </div>
        ))}
    </div>
  );
}
