import { useMemo, type ReactNode } from "react";
import { Field, NumberInput, ScopePicker, Segmented, Select, Switch, TagInput, Text } from "@logicplanes/kaeso-ui";
import type { LimitView, OrgLimitView } from "~/api/generated/types";
import { scopeSentence, type ScopeModel } from "./limit-scope";
import { useModelPickerProviders, useOrgProviderKeys, useProviders } from "./providers";
import { USD } from "~/format/currency";
import { currencySymbol } from "~/format/prices";
import { limitKindLabel, limitUnit } from "~/format/labels";
import { t } from "~/i18n";
import { useOrgCurrency } from "./org-money";

export type LimitKind = "request_rate" | "token_rate" | "token_budget" | "spend_budget" | "tool_call_rate";
type BudgetPeriod = "day" | "month" | "total";

export interface LimitDraft {
  kind: LimitKind;
  amount: string;
  period: "minute" | BudgetPeriod;
  /** The scope: catalogue models (an organization's limit: `provider/model`) and provider ids; both empty, every request. */
  models: string[];
  providers: string[];
  hard: boolean;
  alert_thresholds: number[];
}

/** A limit as the editor edits it, to change it or to make the same limit for someone else. */
export const draftOf = (limit: LimitView | OrgLimitView): LimitDraft => ({
  kind: limit.kind as LimitDraft["kind"],
  amount: limit.amount,
  period: limit.period as LimitDraft["period"],
  models: [...limit.models],
  providers: [...limit.providers],
  hard: limit.hard,
  alert_thresholds: limit.alert_thresholds,
});

export const newLimit = (): LimitDraft => ({
  kind: "spend_budget",
  amount: "",
  period: "month",
  models: [],
  providers: [],
  hard: true,
  alert_thresholds: [50, 80, 100],
});

export const isRate = (k: LimitKind) => k === "request_rate" || k === "token_rate" || k === "tool_call_rate";

export const alertThresholds = (d: LimitDraft): number[] => (isRate(d.kind) ? [] : d.alert_thresholds);

const KINDS: LimitKind[] = ["spend_budget", "token_budget", "request_rate", "token_rate", "tool_call_rate"];
const kindHelp = (k: LimitKind, currency: string): string => {
  switch (k) {
    case "spend_budget":
      return currency === USD
        ? t("kaeso.limitEditor.spendHelp", "US dollars per day, month or in total")
        : t("kaeso.limitEditor.spendInHelp", "Spend in {currency} per day, month or in total", { currency });
    case "token_budget":
      return t("kaeso.limitEditor.tokenBudgetHelp", "Tokens per day, month or in total");
    case "request_rate":
      return t("kaeso.limitEditor.requestRateHelp", "Requests per minute");
    case "tool_call_rate":
      return t("kaeso.limitEditor.toolCallRateHelp", "Tool calls through the MCP portal per minute");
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
  if (d.kind !== "spend_budget" && !Number.isInteger(amount)) return t("kaeso.limitEditor.wholeNumbers", "Requests and tokens are whole numbers.");
  if (alertThresholds(d).some((p) => p < 1 || p > 100)) return t("kaeso.limitEditor.thresholdRange", "Alert thresholds are between 1 and 100 percent.");
  if (alertThresholds(d).length > 10) return t("kaeso.limitEditor.thresholdCount", "Set up to 10 alert thresholds.");
  return null;
}

export const scopeOf = (d: LimitDraft) => (d.kind === "tool_call_rate" ? { models: [], providers: [] } : { models: d.models, providers: d.providers });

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
  };
}

export function LimitEditor({
  org,
  value,
  onChange,
  models,
  fixedKind = false,
  where,
  alertHint,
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
}) {
  const set = (patch: Partial<LimitDraft>) => onChange({ ...value, ...patch });
  const currency = useOrgCurrency(org);
  const rate = isRate(value.kind);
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
              period: isRate(k as LimitKind) ? "minute" : value.period === "minute" ? "month" : value.period,
              ...(k === "tool_call_rate" ? { models: [], providers: [] } : {}),
            })
          }
          options={KINDS.map((k) => ({ value: k, label: limitKindLabel(k), description: kindHelp(k, currency) }))}
        />
      )}
      {value.kind !== "tool_call_rate" && (
        <div className="flex flex-col gap-8">
          <ScopePicker
            label={t("kaeso.limitEditor.scope", "Counts requests to")}
            everyLabel={t("kaeso.limitEditor.everyRequest", "Every provider and model")}
            providers={providers}
            models={[...models]}
            value={{ models: value.models, providers: value.providers }}
            onValueChange={(scope) => set({ models: scope.models, providers: scope.providers })}
          />
          <Text variant="small" tone="secondary" aria-live="polite">
            {scopeSentence(value, models, (id) => names.name(id))}
          </Text>
        </div>
      )}
      {where}
      <NumberInput
        label={t("kaeso.limitEditor.amount", "Amount")}
        value={value.amount}
        onValueChange={(amount) => set({ amount })}
        min="0"
        step={value.kind === "spend_budget" ? "0.01" : "1"}
        unit={limitUnit(value.kind, currency)}
        {...(value.kind === "spend_budget" ? { prefix: currencySymbol(currency) } : {})}
      />
      {rate ? (
        <Text variant="small" tone="secondary">
          {t("kaeso.limitEditor.rateHint", "Rates count over a sliding minute and always refuse requests above them.")}
        </Text>
      ) : (
        !fixedKind && (
          <Field
            label={t("kaeso.limitEditor.period", "Period")}
            description={t("kaeso.limitEditor.periodHint", "UTC calendar days and months; Total never resets.")}
          >
            <Segmented
              aria-label={t("kaeso.limitEditor.period", "Period")}
              value={value.period}
              onValueChange={(p) => set({ period: p as BudgetPeriod })}
              options={[
                { value: "day", label: t("kaeso.limitEditor.day", "Day") },
                { value: "month", label: t("kaeso.limitEditor.month", "Month") },
                { value: "total", label: t("common.total", "Total") },
              ]}
              fullWidth
            />
          </Field>
        )
      )}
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
      {!rate && (
        <TagInput
          label={t("kaeso.limitEditor.alertAt", "Alert at")}
          description={alertHint ?? t("kaeso.limitEditor.alertAtHint", "Percent of the amount; owners, admins and key owners get an email at each.")}
          value={value.alert_thresholds.map(String)}
          onValueChange={(tags) =>
            set({
              alert_thresholds: [...new Set(tags.map(Number).filter((n) => Number.isInteger(n)))].sort((a, b) => a - b),
            })
          }
          validate={(v) =>
            /^\d+$/.test(v) && Number(v) >= 1 && Number(v) <= 100 ? true : t("kaeso.limitEditor.wholePercent", "A whole percent between 1 and 100")
          }
        />
      )}
    </div>
  );
}
