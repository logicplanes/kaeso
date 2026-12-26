import { dateFormatter, formatNumber } from "@logicplanes/kaeso-ui/format";
import { locale, t } from "~/i18n";
import { timeTaken } from "~/format/time-taken";
import { dayKey, inZone } from "~/format/zone";

export function microseconds(us: number): string {
  if (us >= 1000) return timeTaken(us / 1000);
  return t("logs.inspector.microseconds", "{us} µs", { us: formatNumber(us, { maximumFractionDigits: 0 }) });
}

export function startedLabel(iso: string, now = new Date()): string {
  const d = new Date(iso);
  const when =
    dayKey(d) === dayKey(now)
      ? dateFormatter({ hour: "2-digit", minute: "2-digit", second: "2-digit", hourCycle: "h23", ...inZone() }, locale())(d)
      : dateFormatter({ day: "numeric", month: "short", ...inZone() }, locale())(d);
  return t("logs.inspector.started", "Started {when}", { when });
}
