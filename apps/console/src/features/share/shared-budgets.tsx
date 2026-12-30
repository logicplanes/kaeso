import { Text } from "@logicplanes/kaeso-ui";
import { dateFormatter, formatPercent } from "@logicplanes/kaeso-ui/format";
import type { SharedLimit, SharedView } from "~/api/generated/types";
import { joinClauses, limitKindLabel, windowLabel } from "~/format/labels";
import { limitAmount } from "~/format/limit-use";
import { locale, t } from "~/i18n";
import { TilesHead } from "~/kaeso/tiles/head";
import { useMinute } from "~/kaeso/use-minute";
import { countedAt } from "./shared-view";

const CENTS = { decimals: 2 };
const NEAR = 0.8;

// A snapshot kept before windows had starts knows only UTC days and months.
function startOf(l: SharedLimit, end: number): number | undefined {
  if (l.window_start) return Date.parse(l.window_start);
  if (l.period !== "day" && l.period !== "month") return undefined;
  const start = new Date(end);
  if (l.period === "day") start.setUTCDate(start.getUTCDate() - 1);
  else start.setUTCMonth(start.getUTCMonth() - 1);
  return start.getTime();
}

export interface Pace {
  /** How much of its window is over, from 0 to 1. */
  time: number;
  /** What it comes to by the window's end, in the unit of its amount. */
  ahead: number;
  /** When it is used up at this pace, where that is before the window ends. */
  until: number | undefined;
}

/** Where a budget is heading at its pace so far; nothing for one without a window that runs now. */
export function paceOf(l: SharedLimit, now: number): Pace | undefined {
  if (!l.used || !l.resets_at) return undefined;
  const end = Date.parse(l.resets_at);
  const start = startOf(l, end);
  if (start === undefined) return undefined;
  const time = (now - start) / (end - start);
  if (time <= 0 || time > 1) return undefined;
  const used = Number(l.used);
  const until = used > 0 ? start + ((now - start) * Number(l.amount)) / used : Infinity;
  return { time, ahead: used / time, until: until < end ? until : undefined };
}

export function limitName(l: SharedLimit): string {
  if (l.level === "project") return t("kaeso.share.project", "The project");
  if (l.name) return l.name;
  return l.level === "key"
    ? t("kaeso.share.keyNumber", "Key {n}", { n: Number(l.number) })
    : t("kaeso.share.memberNumber", "Member {n}", { n: Number(l.number) });
}

// A shared link carries no names of an organization's own providers, so one of those shows by its id, a model as `provider/model`;
// a snapshot made before scopes held several entries has only `model`.
const scope = (l: { model?: string | null; models?: string[]; providers?: string[] }): string =>
  new Intl.ListFormat(locale(), { type: "conjunction" }).format([...(l.providers ?? []), ...(l.models?.length ? l.models : l.model ? [l.model] : [])]);

const isBudget = (l: SharedLimit) => l.kind.endsWith("_budget") && l.used != null && l.period !== "session";
const spentOf = (l: SharedLimit) => (Number(l.amount) > 0 ? Number(l.used) / Number(l.amount) : 0);
const write = (l: SharedLimit, v: number | string) => limitAmount(l.kind, v, { ...CENTS, currency: l.currency }).short;

/** A day, or for a window of a day or less the time of it: the reader's own, and on paper that of the install's zone, like the time it was counted. */
const moment = (l: SharedLimit, at: number, zone: string | undefined) => {
  const hours = l.period === "hour" || l.period === "day";
  return dateFormatter(
    {
      ...(hours ? { hour: "2-digit", minute: "2-digit", hourCycle: "h23", ...(zone ? { timeZoneName: "short" } : {}) } : { day: "numeric", month: "long" }),
      ...(zone ? { timeZone: zone } : {}),
    },
    locale(),
  )(new Date(at));
};

/** What becomes of a budget, in one sentence. */
export function outlook(l: SharedLimit, now: number, zone?: string): string {
  const over = Number(l.used ?? 0) - Number(l.amount);
  if (isBudget(l) && over >= 0) {
    if (l.hard)
      return l.resets_at
        ? t("kaeso.share.usedUpUntil", "Used up; requests stop until {when}", { when: moment(l, Date.parse(l.resets_at), zone) })
        : t("kaeso.share.usedUp", "Used up; requests stop");
    return over > 0
      ? t("kaeso.share.over", "Over by {amount}; requests go on", { amount: write(l, over) })
      : t("kaeso.share.usedUpSoft", "Used up; requests go on");
  }
  const pace = paceOf(l, now);
  if (pace?.until) return t("kaeso.share.lastsUntil", "Used up at this pace: {when}", { when: moment(l, pace.until, zone) });
  if (pace) return t("kaeso.share.forecast", "Heading for {amount} at this pace", { amount: write(l, pace.ahead.toFixed(6)) });
  return l.hard ? t("kaeso.share.hard", "Requests stop once it's used up") : t("kaeso.share.soft", "Only alerts once it's used up");
}

/** The budget the page leads with: the project's before a member's or a key's, then the one closest to its end. */
export const leadOf = (limits: SharedLimit[]): SharedLimit | undefined =>
  [...limits].filter(isBudget).sort((a, b) => Number(b.level === "project") - Number(a.level === "project") || spentOf(b) - spentOf(a))[0];

const tone = (l: SharedLimit) => (spentOf(l) >= 1 ? "over" : spentOf(l) >= NEAR ? "near" : "fine");

// A snapshot's budgets stand as they were when it was taken.
const useNow = (v: SharedView) => {
  const minute = useMinute();
  return v.live ? minute : Date.parse(countedAt(v));
};

/** What the line in a budget's bar means, where one has it. */
export function BudgetKey({ v }: { v: SharedView }) {
  const now = useNow(v);
  if (!v.limits.some((l) => paceOf(l, now))) return null;
  return (
    <div className="shared-key">
      <span>
        <i aria-hidden className="shared-time" />
        {t("kaeso.share.timePassed", "How much of the time has passed")}
      </span>
    </div>
  );
}

/** A project's budgets: the one that matters most in a sentence and a tile of its own, the others beside each other. */
export function SharedBudgets({ v, zone }: { v: SharedView; zone: string | undefined }) {
  const now = useNow(v);
  const lead = leadOf(v.limits);
  if (v.limits.length === 0)
    return (
      <div className="shared-stage shared-empty">
        <Text as="p" variant="title">
          {t("kaeso.share.noLimits", "The project has no limits or budgets that this link shows.")}
        </Text>
      </div>
    );
  const ordered = lead ? [lead, ...v.limits.filter((l) => l !== lead)] : v.limits;
  return (
    <>
      {lead && (
        <div className="shared-head">
          <TilesHead
            figure={formatPercent(spentOf(lead), 0)}
            says={t("kaeso.share.budgetUsed", "{level, select, project {of the project's budget is used} other {of the budget of {name} is used}}", {
              level: lead.level,
              name: limitName(lead),
            })}
            detail={[outlook(lead, now, zone)]}
          />
        </div>
      )}
      <div className="shared-budgets">
        {ordered.map((l, i) => {
          const about = [limitKindLabel(l.kind, l.measure), windowLabel(l), scope(l)].filter(Boolean).join(" · ");
          return (
            <section key={i} aria-label={joinClauses(limitName(l), about)} data-lead={l === lead || undefined} className="shared-budget">
              <h2>
                <Text weight="medium">{limitName(l)}</Text> <Text tone="secondary">{about}</Text>
              </h2>
              <div className="mt-auto">
                <p>
                  <Text variant="title-lg" weight="medium" tabular>
                    {write(l, l.used ?? l.amount)}
                  </Text>{" "}
                  {l.used != null && (
                    <Text tone="secondary" tabular>
                      {t("kaeso.share.ofAmount", "of {amount}", { amount: write(l, l.amount) })}
                    </Text>
                  )}
                </p>
                <Text as="p" tabular>
                  {outlook(l, now, zone)}
                </Text>
              </div>
              {l.used != null && <Bar l={l} time={paceOf(l, now)?.time} />}
            </section>
          );
        })}
      </div>
    </>
  );
}

/** What is used of a budget, and a line where the time stands. */
function Bar({ l, time }: { l: SharedLimit; time: number | undefined }) {
  const used = Math.min(1, spentOf(l));
  return (
    <div className="shared-used">
      <meter aria-label={limitName(l)} max={100} value={Math.round(used * 100)} className="sr-only" />
      <svg aria-hidden>
        <rect data-tone={tone(l)} width={`${used * 100}%`} height="26" y="5" />
        {time !== undefined && <rect data-time="" x={`${time * 100}%`} width="1" height="31" />}
      </svg>
    </div>
  );
}
