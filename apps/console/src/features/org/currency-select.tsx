import { useQuery } from "@tanstack/react-query";
import type { ComponentProps } from "react";
import type { ExchangeRates } from "~/api/generated/types";
import { exchangeRatesQuery } from "~/api/queries/exchange-rates";
import { USD } from "~/format/currency";
import { currencyName } from "~/format/prices";
import { t } from "~/i18n";
import { SavedSelect } from "~/kaeso/saved-select";

/** Why the install can only show US dollars, or nothing while it has other rates. */
function onlyDollars(rates: ExchangeRates | undefined): string | undefined {
  if (!rates || rates.rates.some((r) => r.currency !== USD)) return undefined;
  return rates.fetching
    ? t("kaeso.currency.noRates", "No exchange rates yet: Kaeso fetches the ECB's once a working day")
    : t("kaeso.currency.ratesOff", "Exchange rates are off on this install");
}

export function CurrencySelect({ value, save }: Pick<ComponentProps<typeof SavedSelect>, "value" | "save">) {
  const rates = useQuery(exchangeRatesQuery);
  const none = onlyDollars(rates.data);
  const stuck = value === USD ? none : undefined;
  const listed = (rates.data?.rates ?? []).map((r) => r.currency);
  const codes = [...new Set([USD, ...listed, value])];
  return (
    <SavedSelect
      aria-label={t("kaeso.currency.label", "Currency")}
      size="sm"
      value={value}
      disabled={!rates.data || !!stuck}
      disabledReason={stuck}
      save={save}
      options={codes.map((code) => ({ value: code, label: code, description: currencyName(code) }))}
    />
  );
}
