import { t } from "~/i18n";

/** The one name of the days a period is held against, wherever their line or their figures stand. */
export const previousDays = (count: number) => t("format.period.previousDays", "{count, plural, one {Previous day} other {Previous # days}}", { count });
