import { formatNumber } from "@logicplanes/kaeso-ui/format";
import type { FeedbackView } from "~/api/generated/types";
import { t } from "~/i18n";

/** A score as the log writes it: yes or no for one sent as `true` or `false`, else the number. */
export const scoreText = (f: Pick<FeedbackView, "kind" | "score">): string =>
  f.kind === "boolean" ? (f.score >= 0.5 ? t("logs.feedback.yes", "Yes") : t("logs.feedback.no", "No")) : formatNumber(f.score, { maximumFractionDigits: 3 });

export const namedScore = (f: Pick<FeedbackView, "kind" | "score" | "name">): string =>
  t("logs.feedback.named", "{name}: {score}", { name: f.name, score: scoreText(f) });
