import { useMemo, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { Collapsible, Field, NumberInput, Segmented, Select, Switch, TagInput } from "@logicplanes/kaeso-ui";
import { ModelPicker } from "@logicplanes/kaeso-ui/playground";
import type { LimitView, OrgLimitView } from "~/api/generated/types";
import { orgQuery } from "~/api/queries/orgs";
import { useInstanceZone } from "~/api/instance-zone";
import { hourLabel, weekdayName } from "~/format/time-zones";
import { limitAmount } from "~/format/limit-use";
import { windowLength } from "~/format/labels";
import { everyRequest, scopeList, scopeSentence, type ScopeModel } from "./limit-scope";
import { useModelPickerProviders, useOrgProviderKeys, useProviders } from "./providers";
import { USD } from "~/format/currency";
import { currencySymbol } from "~/format/prices";
import { limitKindLabel, limitUnit } from "~/format/labels";
import { useSendsEmail } from "~/auth/sends-email";
import { t } from "~/i18n";
import { useOrgCurrency } from "./org-money";

export type LimitKind = "request_rate" | "token_rate" | "token_budget" | "spend_budget" | "tool_call_rate" | "request_budget" | "tool_call_budget" | "duration";
type BudgetPeriod = "hour" | "day" | "week" | "month" | "total" | "session";
export type Measure = "all" | "input" | "output" | "cached";
export const WEEKDAYS = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"] as const;
export type Weekday = (typeof WEEKDAYS)[number];

export interface LimitDraft {
  kind: LimitKind;
  amount: string;
  period: "minute" | BudgetPeriod;
  /** The scope: catalogue models (an organization's limit: `provider/model`) and provider ids; both empty, every request. */
  models: string[];
  providers: string[];
  hard: boolean;
  /** Percents as they were typed: what isn't one stays in its field and says so, instead of going away. */
  alert_thresholds: string[];
  rolling: number | null;
  reset_hour: number;
  week_starts_on: Weekday;
  reset_day: number;
  measure: Measure;
}

/** A limit as the editor edits it, to change it or to make the same limit for someone else. */
export const draftOf = (limit: LimitView | OrgLimitView): LimitDraft => ({
  kind: limit.kind as LimitDraft["kind"],
  amount: limit.amount,
  period: limit.period as LimitDraft["period"],
  models: [...limit.models],
  providers: [...limit.providers],
  hard: limit.hard,
  alert_thresholds: limit.alert_thresholds.map(String),
  rolling: limit.rolling ?? null,
  reset_hour: limit.reset_hour,
  week_starts_on: limit.week_starts_on as Weekday,
  reset_day: limit.reset_day,
  measure: limit.measure as Measure,
});

export const newLimit = (): LimitDraft => ({
  kind: "spend_budget",
  amount: "",
  period: "month",
  models: [],
  providers: [],
  hard: true,
  alert_thresholds: ["50", "80", "100"],
  rolling: null,
  reset_hour: 0,
  week_starts_on: "monday",
  reset_day: 1,
  measure: "all",
});

export const isRate = (k: LimitKind) => k === "request_rate" || k === "token_rate" || k === "tool_call_rate";
export const countsTokens = (k: LimitKind) => k === "token_budget" || k === "token_rate";
/** Counts what one agent session does, so it is only a session's limit. */
export const onlyPerSession = (k: LimitKind) => k === "tool_call_budget" || k === "duration";
/** Counts no models or providers: every tool, or the whole session. */
const countsEverything = (k: LimitKind) => k === "tool_call_rate" || k === "duration";
const SESSION_MINUTES_MAX = 43_200;

const periodFor = (kind: LimitKind, period: LimitDraft["period"]): LimitDraft["period"] => {
  if (isRate(kind)) return "minute";
  if (onlyPerSession(kind)) return "session";
  return period === "minute" ? "month" : period;
};
export const canRoll = (d: Pick<LimitDraft, "kind" | "period">) => !isRate(d.kind) && (d.period === "hour" || d.period === "day");
const ROLLING_MAX = { hour: 720, day: 90 } as const;

const isPercent = (typed: string) => /^\d+$/.test(typed) && Number(typed) >= 1 && Number(typed) <= 100;
export const alertThresholds = (d: LimitDraft): number[] => (isRate(d.kind) ? [] : d.alert_thresholds.filter(isPercent).map(Number));
/** The percents in their order, each once and without its sign, and after them what isn't one. */
const sortedAlerts = (typed: string[]): string[] => {
  const plain = [...new Set(typed.map((v) => v.replace(/(\d)%$/, "$1")).map((v) => (isPercent(v) ? String(Number(v)) : v)))];
  return [...plain.filter(isPercent).sort((a, b) => Number(a) - Number(b)), ...plain.filter((v) => !isPercent(v))];
};

const KINDS: LimitKind[] = ["spend_budget", "token_budget", "request_budget", "request_rate", "token_rate", "tool_call_rate", "tool_call_budget", "duration"];
const kindHelp = (k: LimitKind, currency: string): string => {
  switch (k) {
    case "spend_budget":
      return currency === USD
        ? t("kaeso.limitEditor.spendHelp", "US dollars per hour, day, week, month or in total")
        : t("kaeso.limitEditor.spendInHelp", "Spend in {currency} per hour, day, week, month or in total", { currency });
    case "token_budget":
      return t("kaeso.limitEditor.tokenBudgetHelp", "Tokens per hour, day, week, month or in total");
    case "request_budget":
      return t("kaeso.limitEditor.requestBudgetHelp", "Requests per hour, day, week, month or in total");
    case "request_rate":
      return t("kaeso.limitEditor.requestRateHelp", "Requests per minute");
    case "tool_call_rate":
      return t("kaeso.limitEditor.toolCallRateHelp", "Tool calls through the MCP portal per minute");
    case "tool_call_budget":
      return t("kaeso.limitEditor.toolCallBudgetHelp", "Tool calls the models make in one agent session");
    case "duration":
      return t("kaeso.limitEditor.durationHelp", "Minutes one agent session may run");
    default:
      return t("kaeso.limitEditor.tokenRateHelp", "Tokens per minute");
  }
};

const SPEND_CAP = 1_000_000_000n;

function exceedsSpendCap(amount: string): boolean {
  const digits = /^(\d+)(?:\.(\d*))?$/.exec(amount.trim());
  if (!digits) return Number(amount) > Number(SPEND_CAP);
  const [, whole = "0", fraction = ""] = digits;
  const dollars = BigInt(whole);
  return dollars > SPEND_CAP || (dollars === SPEND_CAP && /[1-9]/.test(fraction));
}

// The gateway checks a budget in another currency against the dollar cap at the latest rate.
export function limitProblem(d: LimitDraft, currency: string = USD): string | null {
  const amount = Number(d.amount);
  if (!d.amount || !Number.isFinite(amount) || amount <= 0) return t("kaeso.limitEditor.amountAboveZero", "Enter an amount above zero.");
  if (d.kind === "spend_budget" && currency === USD && exceedsSpendCap(d.amount))
    return t("kaeso.limitEditor.spendRange", "Enter an amount up to 1,000,000,000 USD.");
  if (onlyPerSession(d.kind) && !Number.isInteger(amount)) return t("kaeso.limitEditor.wholeSessionNumbers", "Tool calls and minutes are whole numbers.");
  if (d.kind !== "spend_budget" && !Number.isInteger(amount)) return t("kaeso.limitEditor.wholeNumbers", "Requests and tokens are whole numbers.");
  if (d.kind === "duration" && amount > SESSION_MINUTES_MAX)
    return t("kaeso.limitEditor.durationRange", "A session's duration is at most 43,200 minutes (30 days).");
  if (!isRate(d.kind) && !d.alert_thresholds.every(isPercent)) return t("kaeso.limitEditor.thresholdRange", "Alert thresholds are between 1 and 100 percent.");
  if (alertThresholds(d).length > 10) return t("kaeso.limitEditor.thresholdCount", "Set up to 10 alert thresholds.");
  if (!isRate(d.kind) && d.period === "month" && (!Number.isInteger(d.reset_day) || d.reset_day < 1 || d.reset_day > 28))
    return t("kaeso.limitEditor.resetDayRange", "The month's reset day is 1 to 28.");
  if (canRoll(d) && d.rolling !== null) {
    const most = ROLLING_MAX[d.period as "hour" | "day"];
    if (!Number.isInteger(d.rolling) || d.rolling < 1 || d.rolling > most)
      return d.period === "hour"
        ? t("kaeso.limitEditor.rollingHours", "A rolling window is 1 to 720 hours.")
        : t("kaeso.limitEditor.rollingDays", "A rolling window is 1 to 90 days.");
  }
  return null;
}

export function windowBody(d: LimitDraft) {
  const rolling = canRoll(d) && d.rolling !== null;
  const calendar = !isRate(d.kind) && !rolling;
  return {
    ...(rolling ? { rolling: d.rolling } : {}),
    ...(calendar && (d.period === "day" || d.period === "week" || d.period === "month") && d.reset_hour !== 0 ? { reset_hour: d.reset_hour } : {}),
    ...(calendar && d.period === "week" && d.week_starts_on !== "monday" ? { week_starts_on: d.week_starts_on } : {}),
    ...(calendar && d.period === "month" && d.reset_day !== 1 ? { reset_day: d.reset_day } : {}),
    ...(countsTokens(d.kind) && d.measure !== "all" ? { measure: d.measure } : {}),
  };
}

const rollingLength = (d: LimitDraft): string | null => (canRoll(d) && d.rolling !== null ? windowLength(d.period, d.rolling) : null);

// Two limits count against the same window only with the same period, rolling length and tokens, as the gateway compares them.
export const sameWindow = (l: { kind: string; period: string; rolling?: number | null; measure?: string }, d: LimitDraft): boolean =>
  l.kind === d.kind &&
  l.period === (isRate(d.kind) ? "minute" : d.period) &&
  (l.rolling ?? null) === (canRoll(d) ? d.rolling : null) &&
  (l.measure ?? "all") === (countsTokens(d.kind) ? d.measure : "all");

export const scopeOf = (d: LimitDraft) => (countsEverything(d.kind) ? { models: [], providers: [] } : { models: d.models, providers: d.providers });

export function limitBody(d: LimitDraft) {
  const scope = scopeOf(d);
  return {
    kind: d.kind,
    amount: d.amount,
    period: isRate(d.kind) ? "minute" : d.period,
    ...(scope.models.length ? { models: scope.models } : {}),
    ...(scope.providers.length ? { providers: scope.providers } : {}),
    hard: isRate(d.kind) ? true : d.hard,
    alert_thresholds: alertThresholds(d),
    ...windowBody(d),
  };
}

export function useLimitZone(org: string): string | null {
  const own = useQuery(orgQuery(org)).data?.limits_time_zone ?? null;
  const instance = useInstanceZone();
  return own ?? instance;
}

export function countText(kind: LimitKind, count: number, measure: Measure): string {
  if (countsTokens(kind))
    return t(
      "kaeso.limitSentence.tokens",
      "{count, plural, one {# {measure, select, input {input token} output {output token} cached {cached token} other {token}}} other {# {measure, select, input {input tokens} output {output tokens} cached {cached tokens} other {tokens}}}}",
      { count, measure },
    );
  if (kind === "tool_call_rate" || kind === "tool_call_budget")
    return t("kaeso.limitSentence.toolCalls", "{count, plural, one {# tool call} other {# tool calls}}", { count });
  if (kind === "duration") return t("kaeso.limitSentence.minutes", "{count, plural, one {# minute} other {# minutes}}", { count });
  return t("kaeso.limitSentence.requests", "{count, plural, one {# request} other {# requests}}", { count });
}

/** The limit read back, for one that counts only some providers and models. */
export function limitSentence(d: LimitDraft, models: readonly ScopeModel[], providerName: (id: string) => string, currency: string): string {
  const amount = d.kind === "spend_budget" ? limitAmount(d.kind, d.amount, { currency }).short : countText(d.kind, Number(d.amount), d.measure);
  const length = rollingLength(d);
  const window = t(
    "kaeso.limitSentence.window",
    "{period, select, minute {a minute} hour {an hour} day {a day} week {a week} month {a month} rolling {in any {length}} session {in each agent session} other {in total}}",
    { period: isRate(d.kind) ? "minute" : length !== null ? "rolling" : d.period, length: length ?? "" },
  );
  // A count of requests or tool calls says where they go; money and tokens say whose requests they count.
  const counts = d.kind === "request_rate" || d.kind === "request_budget" || d.kind === "tool_call_budget";
  const list = scopeList(d, models, providerName);
  return counts
    ? t("kaeso.limitSentence.countTo", "Up to {amount} {window} to {list}.", { amount, window, list })
    : t("kaeso.limitSentence.to", "Up to {amount} {window} for requests to {list}.", { amount, window, list });
}

export function LimitEditor({
  org,
  value,
  onChange,
  models,
  fixedKind = false,
  where,
  alertHint,
  preview,
}: {
  org: string;
  value: LimitDraft;
  onChange: (d: LimitDraft) => void;
  models: readonly ScopeModel[];
  fixedKind?: boolean;
  /** Where it counts, right after what it counts: the projects of an organization's limit. */
  where?: ReactNode;
  /** Who gets the alerts, when not the project's owners, admins and key owners. */
  alertHint?: string | undefined;
  /** What it would have used so far, under the amount and the period it speaks of. */
  preview?: ReactNode;
}) {
  const set = (patch: Partial<LimitDraft>) => onChange({ ...value, ...patch });
  const currency = useOrgCurrency(org);
  const rate = isRate(value.kind);
  const zone = useLimitZone(org);
  const length = rollingLength(value);
  const rolling = length !== null;
  const calendar = !rate && !rolling;
  const names = useProviders(org);
  const { keys } = useOrgProviderKeys(org);
  // Other providers stay reachable by search: voice listings reach ElevenLabs without a model, and
  // not everyone may read the organization's keys.
  const listed = useMemo(
    () =>
      new Set([...models.map((m) => m.provider), ...keys.map((k) => k.provider), ...names.list.filter((p) => p.custom).map((p) => p.id), ...value.providers]),
    [models, keys, names.list, value.providers],
  );
  const offered = useModelPickerProviders(
    org,
    useMemo(() => [...new Set([...listed, ...names.list.map((p) => p.id)])], [listed, names.list]),
  );
  const providers = useMemo(() => offered.map((p) => (listed.has(p.id) ? p : { ...p, searchOnly: true })), [offered, listed]);
  const timed = !fixedKind && !rate && !onlyPerSession(value.kind);
  const mails = useSendsEmail();
  const percents = alertThresholds(value);
  const alertsAt = percents.length
    ? t("kaeso.limitEditor.alertsAt", "Alerts at {list}%", { list: percents.join(", ") })
    : t("kaeso.limitEditor.noAlerts", "No alerts");
  const alerts = (
    <TagInput
      label={t("kaeso.limitEditor.alertAt", "Alert at")}
      description={
        value.period === "session"
          ? t("kaeso.limitEditor.sessionAlertHint", "Percent of the amount; at most one alert an hour, whichever session crosses it.")
          : !mails
            ? t("kaeso.limitEditor.alertNoMail", "Percent of the amount; this install sends no email, so only webhooks get them.")
            : (alertHint ?? t("kaeso.limitEditor.alertAtHint", "Percent of the amount; owners, admins and key owners get an email at each."))
      }
      value={value.alert_thresholds}
      onValueChange={(tags) => set({ alert_thresholds: sortedAlerts(tags) })}
      validate={(v) => isPercent(v) || t("kaeso.limitEditor.wholePercent", "A whole percent between 1 and 100")}
    />
  );
  return (
    <div className="flex flex-col gap-16">
      {!fixedKind && (
        <Select
          label={t("kaeso.limitEditor.kind", "What it limits")}
          fullWidth
          value={value.kind}
          onValueChange={(k) =>
            set({
              kind: k as LimitKind,
              period: periodFor(k as LimitKind, value.period),
              ...(countsEverything(k as LimitKind) ? { models: [], providers: [] } : {}),
              ...(onlyPerSession(k as LimitKind) && value.period !== "session" ? { rolling: null, alert_thresholds: [] } : {}),
            })
          }
          options={KINDS.map((k) => ({ value: k, label: limitKindLabel(k), description: kindHelp(k, currency) }))}
        />
      )}
      <div className="flex flex-col gap-8">
        <div className={timed ? "grid gap-x-12 gap-y-16 sm:grid-cols-2" : "grid"}>
          <NumberInput
            label={t("kaeso.limitEditor.amount", "Amount")}
            value={value.amount}
            onValueChange={(amount) => set({ amount })}
            hideStepper
            min="0"
            step={value.kind === "spend_budget" ? "0.01" : "1"}
            {...(value.kind === "spend_budget"
              ? { prefix: currencySymbol(currency) }
              : { loneMark: "thousands" as const, unit: limitUnit(value.kind, currency) })}
            {...(rate ? { description: t("kaeso.limitEditor.rateHint", "Counted over a sliding minute; requests above it are refused.") } : {})}
            {...(!fixedKind && onlyPerSession(value.kind)
              ? { description: t("kaeso.limitEditor.eachSession", "Counted for each agent session on its own.") }
              : {})}
          />
          {timed && (
            <Select
              label={t("kaeso.limitEditor.period", "Period")}
              fullWidth
              value={value.period}
              onValueChange={(next) => {
                const each = next === "session";
                const was = value.period === "session";
                set({ period: next as LimitDraft["period"], rolling: null, ...(each === was ? {} : { alert_thresholds: each ? [] : ["50", "80", "100"] }) });
              }}
              options={[
                { value: "hour", label: t("kaeso.limitEditor.hour", "Hour") },
                { value: "day", label: t("kaeso.limitEditor.day", "Day") },
                { value: "week", label: t("kaeso.limitEditor.week", "Week") },
                { value: "month", label: t("kaeso.limitEditor.month", "Month") },
                { value: "total", label: t("common.total", "Total"), description: t("kaeso.limitEditor.totalHint", "Never starts afresh") },
                {
                  value: "session",
                  label: t("kaeso.limitEditor.perSession", "Agent session"),
                  description: t("kaeso.limitEditor.perSessionHint", "Each session a coding tool names counts on its own"),
                },
              ]}
            />
          )}
        </div>
        {preview}
      </div>
      {!countsEverything(value.kind) && (
        <ModelPicker
          multiple
          wholeProviders
          appearance="default"
          size="md"
          fullWidth
          label={t("kaeso.limitEditor.scope", "Counts requests to")}
          allLabel={t("kaeso.limitEditor.everyRequest", "Every provider and model")}
          providers={providers}
          options={[...models]}
          value={{ models: value.models, providers: value.providers }}
          onValueChange={(scope) => set({ models: scope.models, providers: scope.providers })}
          description={
            !everyRequest(value) && (
              <span aria-live="polite">
                {limitProblem(value, currency) === null
                  ? limitSentence(value, models, (id) => names.name(id), currency)
                  : scopeSentence(value, models, (id) => names.name(id))}
              </span>
            )
          }
        />
      )}
      {where}
      {!rate && (
        <Switch
          label={t("kaeso.limitEditor.hard", "Refuse requests when used up")}
          description={
            value.hard
              ? t("kaeso.limitEditor.hardHint", "A hard budget: requests are refused once it is used up.")
              : t("kaeso.limitEditor.softHint", "Alerts only: requests continue past it.")
          }
          checked={value.hard}
          onCheckedChange={(hard) => set({ hard })}
        />
      )}
      {fixedKind
        ? !rate && alerts
        : (!rate || countsTokens(value.kind)) && (
            <Collapsible
              flush
              title={t("kaeso.limitEditor.more", "More options")}
              hint={rate ? undefined : alertsAt}
              defaultOpen={rolling || value.reset_hour !== 0 || value.week_starts_on !== "monday" || value.reset_day !== 1 || value.measure !== "all"}
            >
              <div className="flex flex-col gap-16">
                {!rate && alerts}
                {canRoll(value) && (
                  <Field
                    label={t("kaeso.limitEditor.window", "Window")}
                    description={t("kaeso.limitEditor.windowHint", "A calendar period starts afresh; a rolling one counts the last hours or days.")}
                  >
                    <Segmented
                      value={rolling ? "rolling" : "calendar"}
                      onValueChange={(w) => set({ rolling: w === "rolling" ? (value.period === "hour" ? 24 : 7) : null })}
                      options={[
                        { value: "calendar", label: t("kaeso.limitEditor.calendar", "Calendar") },
                        { value: "rolling", label: t("kaeso.limitEditor.rolling", "Rolling") },
                      ]}
                      fullWidth
                    />
                  </Field>
                )}
                {rolling && (
                  <NumberInput
                    loneMark="decimal"
                    label={value.period === "hour" ? t("kaeso.limitEditor.lastHours", "Last hours") : t("kaeso.limitEditor.lastDays", "Last days")}
                    description={length && t("kaeso.limitEditor.rollingHint", "The last {length}, freeing up hour by hour.", { length })}
                    value={value.rolling ? String(value.rolling) : ""}
                    onValueChange={(n) => set({ rolling: n === "" ? 0 : Number(n) })}
                    min="1"
                    max={value.period === "hour" ? "720" : "90"}
                    step="1"
                  />
                )}
                {calendar && (value.period === "day" || value.period === "week" || value.period === "month") && (
                  <Select
                    label={t("kaeso.limitEditor.startsAt", "Starts at")}
                    fullWidth
                    description={
                      zone
                        ? t("kaeso.limitEditor.startsAtZone", "In {zone}.", { zone })
                        : t("kaeso.limitEditor.startsAtInstance", "In the instance's time zone.")
                    }
                    value={String(value.reset_hour)}
                    onValueChange={(h) => set({ reset_hour: Number(h) })}
                    options={Array.from({ length: 24 }, (_, h) => ({ value: String(h), label: hourLabel(h) }))}
                  />
                )}
                {calendar && value.period === "week" && (
                  <Select
                    label={t("kaeso.limitEditor.weekStartsOn", "Week starts on")}
                    fullWidth
                    value={value.week_starts_on}
                    onValueChange={(w) => set({ week_starts_on: w as Weekday })}
                    options={WEEKDAYS.map((w, i) => ({ value: w, label: weekdayName(i) }))}
                  />
                )}
                {calendar && value.period === "month" && (
                  <NumberInput
                    loneMark="decimal"
                    label={t("kaeso.limitEditor.startsOnDay", "Starts on day")}
                    description={t("kaeso.limitEditor.startsOnDayHint", "1 to 28, so every month has it.")}
                    value={value.reset_day ? String(value.reset_day) : ""}
                    onValueChange={(n) => set({ reset_day: n === "" ? 0 : Number(n) })}
                    min="1"
                    max="28"
                    step="1"
                  />
                )}
                {countsTokens(value.kind) && (
                  <Select
                    label={t("kaeso.limitEditor.measure", "Counts")}
                    fullWidth
                    value={value.measure}
                    onValueChange={(m) => set({ measure: m as Measure })}
                    options={[
                      { value: "all", label: t("kaeso.limitEditor.allTokens", "All tokens") },
                      { value: "input", label: t("kaeso.limitEditor.inputTokens", "Input tokens") },
                      { value: "output", label: t("kaeso.limitEditor.outputTokens", "Output tokens") },
                      {
                        value: "cached",
                        label: t("kaeso.limitEditor.cachedTokens", "Cached tokens"),
                        description: t("kaeso.limitEditor.cachedTokensHint", "Read from and written to the provider's cache"),
                      },
                    ]}
                  />
                )}
              </div>
            </Collapsible>
          )}
    </div>
  );
}
