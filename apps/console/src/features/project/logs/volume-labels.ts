import type { LogVolume } from "~/api/queries/log-volume";
import { dateFormatter } from "@logicplanes/kaeso-ui/format";
import { inZone } from "~/format/zone";
import { locale } from "~/i18n";

const HOUR = 3_600_000;

const clock = () => ({ hour: "2-digit", minute: "2-digit", hourCycle: "h23", ...inZone() }) as const;
const day = () => ({ day: "numeric", month: "short", ...inZone() }) as const;
const write = (options: Intl.DateTimeFormatOptions, at: number) => dateFormatter(options, locale())(new Date(at));

/** What each bar covers, for its tooltip and the table. */
export const barSpans = ({ buckets, size }: Pick<LogVolume, "buckets" | "size">): string[] =>
  buckets.map((b) => `${write({ ...day(), ...clock() }, b.start)} – ${write(size >= 24 * HOUR ? { ...day(), ...clock() } : clock(), b.end)}`);

/** The words under the bars: over several days the day, under its first bar only, or parts of a day would repeat its date. */
export const barLabels = ({ buckets, size }: Pick<LogVolume, "buckets" | "size">): string[] => {
  const names = buckets.map((b) => write(buckets.length * size > 48 * HOUR ? day() : clock(), b.start));
  return names.map((name, i) => (name === names[i - 1] ? "" : name));
};
