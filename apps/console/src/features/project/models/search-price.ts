import type { Fields } from "~/api/generated/types";
import { t } from "~/i18n";

export type UnitPrices = NonNullable<Fields["unit_prices"]>;

const SEARCH = "search";

export const searchPriceOf = (units: Fields["unit_prices"]): string => units?.find((u) => u.per === SEARCH)?.usd ?? "";

export const otherUnitPrices = (units: Fields["unit_prices"]): UnitPrices => (units ?? []).filter((u) => u.per !== SEARCH);

export const withSearchPrice = (others: UnitPrices, price: string): UnitPrices =>
  price.trim() ? [...others, { per: SEARCH, of: "input", usd: price.trim() }] : others;

// A model that writes text can search the web, but not one that hears audio alone: a transcription. One whose outputs nobody knows may.
export function maySearch({
  input_modalities: takes,
  output_modalities: gives,
  decisions,
}: Pick<Fields, "input_modalities" | "output_modalities" | "decisions">) {
  if (decisions?.only) return false;
  return !gives?.length || (gives.includes("text") && (!takes?.length || takes.includes("text")));
}

export const searchPriceLabel = () => t("models.field.searchPrice", "Price per web search");
export const perSearch = () => t("models.unit.perSearch", "per search");
