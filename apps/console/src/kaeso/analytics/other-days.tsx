import { Text } from "@logicplanes/kaeso-ui";
import { fullDayLabel, shiftDay } from "~/format/period";
import { t } from "~/i18n";

export interface CountedDays {
  from: string;
  time_zone_since?: string | null;
  time_zone_before?: string | null;
}

/** Says until when a period's days are those of UTC, or of the zone the install had, where it reaches back to them. */
export function OtherDays({ from, time_zone_since: since, time_zone_before: zone }: CountedDays) {
  if (!since || !zone || from >= since) return null;
  const date = fullDayLabel(shiftDay(since, -1));
  return (
    <Text as="p" variant="small" tone="secondary">
      {zone === "UTC"
        ? t("kaeso.analytics.utcUntil", "Days until {date} are UTC days", { date })
        : t("kaeso.analytics.zoneUntil", "Days until {date} are days in {zone}", { date, zone: zone.replaceAll("_", " ") })}
    </Text>
  );
}
