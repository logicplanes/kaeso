import { formatTimeZone } from "@logicplanes/kaeso-ui/format";
import { shiftDay } from "./period";

/** A moment, as the API writes it or as a number. */
type Moment = string | number | Date;

/** The zone, or none, which means this computer's, where the browser is older than the zone and would refuse to write a time in it. */
export function knownZone(zone: string | undefined): string | undefined {
  try {
    new Intl.DateTimeFormat("en", { timeZone: zone });
    return zone;
  } catch {
    return undefined;
  }
}

const writer = (zone: string | undefined, language: string, options: Intl.DateTimeFormatOptions) => {
  const format = new Intl.DateTimeFormat(language, { ...options, timeZone: knownZone(zone) });
  return (at: Moment): string => format.format(new Date(at));
};

/** Writes a moment as the clocks of a zone show it, such as 14:20. */
export const timeIn = (zone: string) => writer(zone, "en-GB", { hour: "2-digit", minute: "2-digit", hourCycle: "h23" });

/** The day a moment is in a zone, such as 2026-12-30; without one, on the clocks of this computer. */
export const dayIn = (zone: string | undefined) => writer(zone, "en-CA", { year: "numeric", month: "2-digit", day: "2-digit" });

export function inZone(): { timeZone?: string } {
  const timeZone = formatTimeZone();
  return timeZone ? { timeZone } : {};
}

export const dayKey = (d: Date): string => dayIn(formatTimeZone())(d);

/** Today, in the install's zone. */
export const today = (now = new Date()): string => dayKey(now);

export function yearOf(d: Date): string {
  return dayKey(d).slice(0, 4);
}

function offsetAt(at: number, timeZone: string): number {
  const parts = new Intl.DateTimeFormat("en-US", {
    timeZone,
    hourCycle: "h23",
    year: "numeric",
    month: "numeric",
    day: "numeric",
    hour: "numeric",
    minute: "numeric",
    second: "numeric",
  }).formatToParts(at);
  const part = (type: Intl.DateTimeFormatPartTypes) => Number(parts.find((p) => p.type === type)?.value);
  const wall = Date.UTC(part("year"), part("month") - 1, part("day"), part("hour"), part("minute"), part("second"));
  return wall - (at - (at % 1000));
}

export function dayStart(day: string): string {
  const [year = 1970, month = 1, date = 1] = day.split("-").map(Number);
  const timeZone = formatTimeZone();
  if (!timeZone) return new Date(year, month - 1, date).toISOString();
  const wall = Date.UTC(year, month - 1, date);
  // The offset at the wall time itself can be an hour off across a change of offset, so take it again at the first guess.
  const guess = wall - offsetAt(wall, timeZone);
  const start = wall - offsetAt(guess, timeZone);
  // Where the clocks skip midnight neither of them shows it, and the day begins with the later one.
  return new Date(start + offsetAt(start, timeZone) === wall ? start : Math.max(guess, start)).toISOString();
}

/** When the hour a moment is in begins on the clocks, which in some zones is at half past or a quarter past in UTC. */
export function hourStart(at: number): number {
  const zone = formatTimeZone();
  const ahead = zone ? offsetAt(at, zone) : -new Date(at).getTimezoneOffset() * 60_000;
  return at - ((at + ahead) % 3_600_000);
}

export const dayEnd = (day: string): string => dayStart(shiftDay(day, 1));
