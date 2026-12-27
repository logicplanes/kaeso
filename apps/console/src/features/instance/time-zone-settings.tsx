import { useMemo } from "react";
import { Button, SettingsRow } from "@logicplanes/kaeso-ui";
import { setFormatTimeZone } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { SettingsView } from "~/api/generated/types";
import { useApiMutation } from "~/auth/mutation";
import { browserTimeZone, clockIn, offsetOf, timeZoneNames } from "~/format/time-zones";
import { SavedCombobox } from "~/kaeso/saved-combobox";
import { toast } from "~/shell/toast";
import { t } from "~/i18n";

export function TimeZoneRows({ settings }: { settings: SettingsView }) {
  const zone = settings.timezone;
  const browser = browserTimeZone();
  const options = useMemo(() => {
    const now = new Date();
    return timeZoneNames(zone).map((name) => ({ value: name, label: name, meta: offsetOf(name, now) }));
  }, [zone]);
  const save = useApiMutation({
    mutationFn: async (timezone: string) => data(await api.PATCH("/platform/v1/instance/settings", { body: { timezone } })),
    invalidates: [["instance"], ["session"]],
    onSuccess: (s) => {
      setFormatTimeZone(s.timezone);
      toast.success(t("instance.timeZoneSaved", "Times now show in {zone}", { zone: s.timezone }));
    },
  });
  return (
    <>
      <SettingsRow
        title={t("instance.timeZone", "Time zone")}
        description={t("instance.timeZoneNow", "For everyone on this install; it is {clock} there.", { clock: clockIn(zone) })}
        control={
          <div className="w-full sm:w-240">
            <SavedCombobox
              aria-label={t("instance.timeZone", "Time zone")}
              size="sm"
              value={zone}
              options={options}
              emptyText={t("instance.noTimeZone", "No time zone matches")}
              save={save.mutateAsync}
              waits={save.isPending}
            />
          </div>
        }
      />
      {browser !== zone && (
        <SettingsRow
          title={t("instance.browserZone", "Your browser's time zone")}
          description={t("instance.browserZoneHint", "{zone}, {offset}", { zone: browser, offset: offsetOf(browser) })}
          control={
            <Button size="sm" loading={save.isPending} onClick={() => save.mutate(browser)}>
              {t("instance.useBrowserZone", "Use this zone")}
            </Button>
          }
        />
      )}
    </>
  );
}
