import { formatPercent } from "@logicplanes/kaeso-ui/format";
import type { EvalView } from "~/api/generated/types";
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
  completed: () => t("project.evals.state.completed", "Completed"),
  cancelled: () => t("project.evals.state.cancelled", "Cancelled"),
  budget_exhausted: () => t("project.evals.state.budgetExhausted", "Budget used up"),
  failed: () => t("project.evals.state.failed", "Failed"),
};

export const stateLabel = (state: string): string => STATE_LABELS[state]?.() ?? state;

export const stateTone = (state: string): "info" | "success" | "warning" | "danger" | "neutral" =>
  state === "running" ? "info" : state === "completed" ? "success" : state === "budget_exhausted" ? "warning" : state === "failed" ? "danger" : "neutral";

export const isOpen = (e: Pick<EvalView, "state">) => e.state === "queued" || e.state === "running";

/** How many of the run's calls have ended, out of all of them. */
export function progress(e: EvalView): { ended: number; total: number } {
  const ended = e.candidates.reduce((n, c) => n + c.done + c.failed, 0);
  return { ended, total: e.item_count * e.candidates.length };
}

export const passRate = (passed: number, scored: number): string => (scored ? formatPercent(passed / scored) : t("project.evals.notScored", "Not scored"));
