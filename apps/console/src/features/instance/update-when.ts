import { dateFormatter, formatDate } from "@logicplanes/kaeso-ui/format";
import type { ReleaseView, UpdatesView, UpdateWeekday } from "~/api/generated/types";
import { weekdayName } from "~/format/time-zones";
import { dayKey, inZone, yearOf } from "~/format/zone";
import { t } from "~/i18n";
import type { DesktopInstall } from "~/shell/desktop";
import { appInstalls, installsByItself, onOwnComputer, skipped } from "./update-status";

export const WEEKDAYS: UpdateWeekday[] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

// In the install's time zone, as every time in the console is.
const HOUR = { hour: "2-digit", minute: "2-digit", hourCycle: "h23" } as const;
const clock = (at: string | Date) => dateFormatter({ ...HOUR, ...inZone() })(at);
const hourOf = (at: string | Date) => Number(clock(at).slice(0, 2));

/** How many days of the calendar until then, not how many times 24 hours. */
const daysTo = (at: string, now: Date) => Math.round((Date.parse(dayKey(new Date(at))) - Date.parse(dayKey(now))) / 86_400_000);

const NIGHT_ENDS = 6;
const EVENING_STARTS = 18;

/** "tonight at 03:00", "today at 14:00", "tomorrow at 14:00", or "on 18 Oct 2026, 03:00" where none of them says it. */
export function whenText(at: string, now: Date = new Date()): string {
  const days = daysTo(at, now);
  const time = clock(at);
  // The small hours are tonight's from the evening before; at noon or at 02:00 the next day's are tomorrow's.
  const ahead = new Date(at) > now && (days === 0 || (days === 1 && hourOf(now) >= EVENING_STARTS));
  const tonight = ahead && hourOf(at) < NIGHT_ENDS;
  if (tonight) return t("instance.updates.tonightAt", "tonight at {time}", { time });
  if (days === 0) return t("instance.updates.todayAt", "today at {time}", { time });
  if (days === 1) return t("instance.updates.tomorrowAt", "tomorrow at {time}", { time });
  return t("instance.updates.onDate", "on {date}", { date: formatDate(at, { time: true }) });
}

/** When the update window opens on the reader's own clock, with its day where a weekly one falls on another; null where that is the install's time. */
export function windowForReader({ schedule: s, next_auto_update_at: next }: UpdatesView["settings"]): string | null {
  if (!next) return null;
  const at = new Date(next);
  const otherDay = s.frequency === "weekly" && (at.getDay() + 6) % 7 !== WEEKDAYS.indexOf(s.weekday);
  const time = dateFormatter(HOUR)(at);
  if (otherDay) return `${weekdayName((at.getDay() + 6) % 7)} ${time}`;
  return at.getHours() === s.hour && at.getMinutes() === 0 ? null : time;
}

/** "Today, 03:00", with the zone where the reader's own clock says another time, or the day alone, with its year only where it is another one. */
export function dayText(at: string, now: Date = new Date()): string {
  if (daysTo(at, now) === 0) {
    const zone = dateFormatter(HOUR)(at) === clock(at) ? {} : { timeZoneName: "short" as const };
    return t("instance.updates.todayTime", "Today, {time}", { time: dateFormatter({ ...HOUR, ...zone, ...inZone() })(at) });
  }
  const year = yearOf(new Date(at)) === yearOf(now) ? {} : { year: "numeric" as const };
  return dateFormatter({ day: "numeric", month: "short", ...year, ...inZone() })(at);
}

/** "yesterday at 18:20", "today at 14:47", or the date and time. */
export function whenChecked(at: string, now: Date = new Date()): string {
  // A server whose clock is ahead of the reader's hasn't checked in the future.
  const past = new Date(at) > now ? now.toISOString() : at;
  return daysTo(past, now) === -1 ? t("instance.updates.yesterdayAt", "yesterday at {time}", { time: clock(past) }) : whenText(past, now);
}

export function outSince(at: string, now: Date = new Date()): string {
  return daysTo(at, now) === 0
    ? t("instance.updates.outToday", "Out since today, {time}", { time: clock(at) })
    : t("instance.updates.outSince", "Out since {date}", { date: formatDate(at) });
}

export function updatingSince(at: string, now: Date = new Date()): string {
  return t("instance.updates.updatingSince", "Updating since {when}", { when: daysTo(at, now) === 0 ? clock(at) : formatDate(at, { time: true }) });
}

/** What happens next with the newest release, if nobody does anything. */
export function nextText(u: UpdatesView, latest: ReleaseView, failed: boolean, app?: DesktopInstall): string {
  if (u.installed_with === "helm") return t("instance.updates.nextHelm", "Updated with Helm; nothing installs from here");
  if (appInstalls(u, app)) return t("instance.updates.nextApp", "The app installs it once it has been in the background for 10 minutes");
  if (onOwnComputer(u, app))
    return app
      ? t("instance.updates.nextRestarts", "Waits for you; Kaeso restarts for it")
      : t("instance.updates.nextComputer", "Updated on the computer it runs on; nothing installs from here");
  if (u.manual === "major") return t("instance.updates.nextMajor", "Waits for you; it never installs by itself");
  if (u.manual || u.updater.state === "outdated") return t("instance.updates.nextSteps", "Waits for you");
  if (u.updater.state === "not_installed") return t("instance.updates.nextNoUpdater", "This install has no updater");
  if (skipped(u) && installsByItself(u))
    return t("instance.updates.nextSkipped", "Nothing tries {version} again; a newer release installs as usual", { version: latest.version });
  if (installsByItself(u) && u.updater.state === "unreachable")
    return t("instance.updates.nextUnreachable", "Installs in the next window once the updater answers");
  const next = u.settings.next_auto_update_at;
  if (!installsByItself(u) || !next) return t("instance.updates.nextManual", "Waits for you; nothing installs by itself");
  const when = whenText(next);
  return failed
    ? t("instance.updates.nextTriesAgain", "Tries again by itself {when}", { when })
    : t("instance.updates.nextByItself", "Installs by itself {when}", { when });
}
