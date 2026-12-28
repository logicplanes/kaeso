import { SettingsRow, Status } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { SettingsView } from "~/api/generated/types";
import { instanceSettingsQuery } from "~/api/queries/instance";
import { useApiMutation } from "~/auth/mutation";
import { toast } from "~/shell/toast";
import { fullDayLabel } from "~/format/period";
import { t } from "~/i18n";
import { SavedSwitch } from "~/kaeso/saved-switch";

export function ExchangeRatesRows({ settings }: { settings: SettingsView }) {
  const rates = settings.exchange_rates;
  const save = useApiMutation({
    mutationFn: async (exchange_rates: boolean) => data(await api.PATCH("/platform/v1/instance/settings", { body: { exchange_rates } })),
    answers: instanceSettingsQuery,
    invalidates: [["instance"], ["exchange-rates"]],
    onSuccess: (s) =>
      toast.success(
        s.exchange_rates.fetch
          ? t("instance.ratesOn", "Kaeso fetches the exchange rates daily")
          : t("instance.ratesOff", "Kaeso no longer fetches exchange rates"),
      ),
  });
  const latest = rates.day ? fullDayLabel(rates.day) : t("instance.noRates", "None yet");
  return (
    <>
      <SettingsRow
        title={t("instance.fetchRates", "Fetch exchange rates")}
        description={t("instance.fetchRatesHint", "Off keeps the rates Kaeso has; without any, only USD.")}
        control={<SavedSwitch aria-label={t("instance.fetchRates", "Fetch exchange rates")} checked={rates.fetch} save={(on) => save.mutateAsync(on)} />}
      />
      <SettingsRow
        title={t("instance.latestRates", "Latest rates")}
        {...(rates.error ? { description: t("instance.ratesFailed", "The last fetch failed: {error}", { error: rates.error }) } : {})}
        value={rates.error ? <Status tone="warning">{latest}</Status> : latest}
      />
    </>
  );
}
