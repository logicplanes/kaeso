import { formatNumber, formatPercent } from "@logicplanes/kaeso-ui/format";
import type { EvalView } from "~/api/generated/types";
import type { Money } from "~/format/currency";
import { t } from "~/i18n";

export type ScorerType = "exact_match" | "contains" | "regex" | "valid_json" | "json_schema" | "judge";

export const SCORER_TYPES: readonly ScorerType[] = ["exact_match", "contains", "regex", "valid_json", "json_schema", "judge"];

const SCORER_NAMES: Record<string, () => string> = {
  exact_match: () => t("project.evals.scorer.exactMatch", "Exact match"),
  contains: () => t("project.evals.scorer.contains", "Contains"),
  regex: () => t("project.evals.scorer.regex", "Regular expression"),
  valid_json: () => t("project.evals.scorer.validJson", "Valid JSON"),
  json_schema: () => t("project.evals.scorer.jsonSchema", "JSON Schema"),
  judge: () => t("project.evals.scorer.judge", "Model as judge"),
};

export const scorerName = (type: string): string => SCORER_NAMES[type]?.() ?? type;

const STATE_LABELS: Record<string, () => string> = {
  queued: () => t("project.evals.state.queued", "Queued"),
  running: () => t("project.evals.state.running", "Running"),
  cancelling: () => t("project.evals.state.cancelling", "Cancelling…"),
  completed: () => t("project.evals.state.completed", "Completed"),
  cancelled: () => t("project.evals.state.cancelled", "Cancelled"),
  budget_exhausted: () => t("project.evals.state.budgetExhausted", "Budget used up"),
  failed: () => t("project.evals.state.failed", "Failed"),
};

export const isOpen = (e: Pick<EvalView, "state">) => e.state === "queued" || e.state === "running";

/** The state people see: an open eval someone cancelled is cancelling until its gateway ends it. */
export const shownState = (e: Pick<EvalView, "state" | "cancel_requested_at">): string => (isOpen(e) && e.cancel_requested_at ? "cancelling" : e.state);

export const stateLabel = (state: string): string => STATE_LABELS[state]?.() ?? state;

export const stateTone = (state: string): "info" | "success" | "warning" | "danger" | "neutral" =>
  state === "running" ? "info" : state === "completed" ? "success" : state === "budget_exhausted" ? "warning" : state === "failed" ? "danger" : "neutral";

/** How many of the run's calls have ended out of all of them, how many run now, and how many it skipped. */
export function progress(e: EvalView): { ended: number; total: number; running: number; skipped: number } {
  const sum = (pick: (c: EvalView["candidates"][number]) => number) => e.candidates.reduce((n, c) => n + pick(c), 0);
  return {
    ended: sum((c) => c.done + c.failed),
    total: e.item_count * e.candidates.length,
    running: sum((c) => c.running),
    skipped: sum((c) => c.skipped),
  };
}

/** The progress in words: the calls that ended, and those running or skipped. */
export function progressLabel(e: EvalView): string {
  const { ended, total, running, skipped } = progress(e);
  const values = { ended: formatNumber(ended), total: formatNumber(total), running: formatNumber(running), skipped: formatNumber(skipped) };
  if (running > 0) return t("project.evals.callsRunning", "{ended} of {total}, {running} running", values);
  if (skipped > 0) return t("project.evals.callsSkipped", "{ended} of {total}, {skipped} skipped", values);
  return t("project.evals.calls", "{ended} of {total}", values);
}

/** Whether an estimate is for models that cost nothing: every price known, and all of them zero. */
export const isFree = (amount: string, complete: boolean): boolean => complete && Number(amount) === 0;

/** An estimate in words: free when its models cost nothing, a lower bound when a price is missing. */
export function estimateText(shown: { money: Money; amount: string }, complete: boolean): string {
  if (isFree(shown.amount, complete)) return t("project.evals.free", "Free");
  const cost = shown.money.cost(shown.amount);
  return complete ? cost : t("project.evals.atLeast", "At least {cost}", { cost });
}

export const passRate = (passed: number, scored: number): string => (scored ? formatPercent(passed / scored) : t("project.evals.notScored", "Not scored"));
