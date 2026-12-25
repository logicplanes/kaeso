import { formatDate, formatRelative } from "@logicplanes/kaeso-ui/format";
import type { KeyView } from "~/api/generated/types";
import { t } from "~/i18n";

const DAY = 86_400_000;

const daysLeft = (expiresAt: string) => Math.ceil((Date.parse(expiresAt) - Date.now()) / DAY);

export function expiryText(k: Pick<KeyView, "expires_at" | "state" | "replaced_by">): { text: string; soon: boolean } {
  if (!k.expires_at) return { text: t("keys.neverExpires", "Never expires"), soon: false };
  if (k.replaced_by && Date.parse(k.expires_at) > Date.now())
    return { text: t("keys.replacedStops", "Replaced; stops {when}", { when: formatRelative(k.expires_at) }), soon: true };
  if (Date.parse(k.expires_at) <= Date.now()) return { text: t("keys.expiredOn", "Expired {date}", { date: formatDate(k.expires_at) }), soon: false };
  const days = daysLeft(k.expires_at);
  return { text: t("keys.expiresIn", "Expires in {days, plural, one {# day} other {# days}}", { days }), soon: days < 7 };
}

const NOTICE_DAYS = 14;

/** What someone would act on, for a row with room for one fact: a key that stopped, or stops within two weeks. */
export function expiryDue(k: Pick<KeyView, "expires_at" | "state" | "replaced_by">): { text: string; tone: "danger" | "warning" } | null {
  if (!k.expires_at || k.state === "archived" || k.state === "disabled") return null;
  if (Date.parse(k.expires_at) <= Date.now()) return { text: t("keys.expired", "Expired"), tone: "danger" };
  return k.replaced_by || daysLeft(k.expires_at) <= NOTICE_DAYS ? { text: expiryText(k).text, tone: "warning" } : null;
}

export function expiryDetail(expiresAt: string): string {
  const date = formatDate(expiresAt);
  if (Date.parse(expiresAt) <= Date.now()) return t("keys.expiredDetail", "{date} (expired)", { date });
  return t("keys.expiresDetail", "{date} (expires in {days, plural, one {# day} other {# days}})", { date, days: daysLeft(expiresAt) });
}
