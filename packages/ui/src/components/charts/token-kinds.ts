import { tokenKindSeries, tokenKindTint } from "@logicplanes/kaeso-tokens";
import { VIZ } from "@logicplanes/taso/charts";
import { VIZ_THIN } from "@logicplanes/taso/parts";
import { englishText, type UiText } from "@logicplanes/taso/i18n";

export type TokenKind = keyof typeof tokenKindSeries;
export const tokenKindColor = (k: TokenKind, thin = false) => {
  if (tokenKindTint[k]) return "var(--k-viz-1-soft)";
  return (thin ? VIZ_THIN : VIZ)[tokenKindSeries[k] - 1]!;
};
export const TOKEN_KIND_ORDER: TokenKind[] = ["input", "cacheRead", "cacheWrite", "output", "reasoning"];
export function tokenKindLabel(kind: TokenKind, t: UiText = englishText): string {
  switch (kind) {
    case "input":
      return t("tokenKind.input", "Input");
    case "output":
      return t("tokenKind.output", "Output");
    case "cacheRead":
      return t("tokenKind.cacheRead", "Cache read");
    case "cacheWrite":
      return t("tokenKind.cacheWrite", "Cache write");
    case "reasoning":
      return t("tokenKind.reasoning", "Reasoning");
  }
}
