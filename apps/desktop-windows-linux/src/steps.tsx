import { Icon, Progress, Spinner, icons } from "@logicplanes/kaeso-ui";
import { useLeft } from "./left";
import { size } from "./sizes";
import type { Locale, Translate } from "./text";
import type { Amount, Step } from "./types";

const unpacks = (amount: Amount | null) => amount?.unit === "bytes" && amount.total !== null && amount.done >= amount.total;

export function Steps({ t, locale, steps, trailing }: { t: Translate; locale: Locale; steps: Step[]; trailing?: string | undefined }) {
  return (
    <ul aria-label={t("step.list")} className="flex flex-col gap-16">
      {steps.map((step) => (
        <li key={step.step} aria-current={step.state === "running" ? "step" : undefined} className="flex gap-12">
          <span aria-hidden className="flex h-22 w-16 shrink-0 items-center justify-center">
            {step.state === "running" ? (
              <Spinner size="sm" />
            ) : step.state === "done" ? (
              <Icon icon={icons.check} size="sm" />
            ) : (
              <span className="step-ahead size-12 rounded-pill" />
            )}
          </span>
          <div className="min-w-0 flex-1">
            <div className="flex items-baseline justify-between gap-16">
              <span
                className={step.state === "ahead" ? "text-body-lg text-fg-secondary" : step.state === "running" ? "text-body-lg font-semibold" : "text-body-lg"}
              >
                {t(`step.${step.step}`)}
                <span className="sr-only">{`, ${t(step.state === "ahead" ? "step.waiting" : step.state === "running" ? "step.running" : "step.done")}`}</span>
              </span>
              {step.state === "running" && (trailing !== undefined || unpacks(step.amount)) && (
                <span className="shrink-0 text-small text-fg-secondary">{trailing ?? t("load.unpacking")}</span>
              )}
            </div>
            {step.state === "running" && step.amount && !unpacks(step.amount) && <Load t={t} locale={locale} amount={step.amount} />}
          </div>
        </li>
      ))}
    </ul>
  );
}

function Load({ t, locale, amount }: { t: Translate; locale: Locale; amount: Amount }) {
  const left = useLeft(amount);
  if (amount.total === null) return null;
  const { done, total } = amount;
  const text =
    amount.unit === "bytes"
      ? t("load.of", { done: size(done, locale), total: size(total, locale) })
      : t("load.part", { done: Math.min(done + 1, total), total });
  return (
    <div className="mt-8">
      <Progress aria-label={t("step.images")} {...(amount.unit === "bytes" ? { value: total === 0 ? 0 : done / total } : {})} />
      <div className="mt-8 flex justify-between gap-16 text-small text-fg-secondary">
        <span className="tabular">{text}</span>
        {left && <span className="tabular">{t(left.key, left.values)}</span>}
      </div>
    </div>
  );
}
