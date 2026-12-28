import { useMemo } from "react";
import { Button, NumberInput, Select, icons } from "@logicplanes/kaeso-ui";
import { currencySymbol } from "~/format/prices";
import { limitUnit } from "~/format/labels";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";
import { limitProblem, type LimitDraft } from "./limit-editor";
import type { ScopeModel } from "./limit-scope";
import { useOrgProviderKeys, useProviders } from "./providers";

export interface ExtraLimit {
  provider: string;
  amount: string;
}

export const extraDraft = (first: LimitDraft, extra: ExtraLimit): LimitDraft => ({
  ...first,
  models: [],
  providers: [extra.provider],
  amount: extra.amount,
});

// The API adds limits one at a time. When one is refused after others were added, the dialog keeps
// only those not added yet, so trying again adds none of them twice.
export async function addEach<T>(
  first: LimitDraft,
  extras: readonly ExtraLimit[],
  add: (d: LimitDraft) => Promise<T>,
  keep: (first: LimitDraft, extras: ExtraLimit[]) => void,
): Promise<{ first: T; count: number }> {
  const made = await add(first);
  let count = 1;
  for (const [i, e] of extras.entries()) {
    try {
      await add(extraDraft(first, e));
      count += 1;
    } catch (error) {
      keep(extraDraft(first, e), extras.slice(i + 1));
      toast.success(
        t("kaeso.moreLimits.addedSome", "{count, plural, one {Added # limit; the others are still here} other {Added # limits; the others are still here}}", {
          count,
        }),
      );
      throw error;
    }
  }
  return { first: made, count };
}

export function extrasProblem(first: LimitDraft, extras: readonly ExtraLimit[], currency: string): string | null {
  for (const e of extras) {
    const problem = limitProblem(extraDraft(first, e), currency);
    if (problem) return problem;
  }
  return null;
}

export function MoreLimits({
  org,
  first,
  models,
  currency,
  value,
  onChange,
}: {
  org: string;
  first: LimitDraft;
  models: readonly ScopeModel[];
  currency: string;
  value: ExtraLimit[];
  onChange: (next: ExtraLimit[]) => void;
}) {
  const names = useProviders(org);
  const { keys } = useOrgProviderKeys(org);
  const offered = useMemo(
    () => [...new Set([...models.map((m) => m.provider), ...keys.map((k) => k.provider), ...names.list.filter((p) => p.custom).map((p) => p.id)])],
    [models, keys, names.list],
  );
  const chosen = new Set([...first.providers, ...value.map((e) => e.provider)]);
  const next = offered.find((p) => !chosen.has(p));
  const set = (i: number, patch: Partial<ExtraLimit>) => onChange(value.map((e, j) => (j === i ? { ...e, ...patch } : e)));
  return (
    <div className="flex flex-col gap-12">
      {value.map((row, i) => (
        <div key={i} className="flex flex-wrap items-end gap-8 sm:flex-nowrap">
          <div className="min-w-0 basis-full sm:flex-1 sm:basis-0">
            <Select
              label={t("kaeso.moreLimits.provider", "Provider")}
              fullWidth
              value={row.provider}
              onValueChange={(provider) => set(i, { provider })}
              options={offered.filter((p) => p === row.provider || !chosen.has(p)).map((p) => ({ value: p, label: names.name(p) }))}
            />
          </div>
          <div className="min-w-0 flex-1">
            <NumberInput
              label={t("kaeso.limitEditor.amount", "Amount")}
              value={row.amount}
              onValueChange={(amount) => set(i, { amount })}
              hideStepper
              min="0"
              step={first.kind === "spend_budget" ? "0.01" : "1"}
              {...(first.kind === "spend_budget"
                ? { prefix: currencySymbol(currency) }
                : { loneMark: "thousands" as const, unit: limitUnit(first.kind, currency) })}
            />
          </div>
          <Button
            variant="ghost"
            icon={icons.close}
            aria-label={t("kaeso.moreLimits.remove", "Remove the limit for {provider}", { provider: names.name(row.provider) })}
            onClick={() => onChange(value.filter((_, j) => j !== i))}
          />
        </div>
      ))}
      {next && (
        <div>
          <Button size="sm" leadingIcon={icons.add} onClick={() => onChange([...value, { provider: next, amount: "" }])}>
            {t("kaeso.moreLimits.add", "Add another provider")}
          </Button>
        </div>
      )}
    </div>
  );
}
