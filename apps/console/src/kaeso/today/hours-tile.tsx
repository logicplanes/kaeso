import type { ReactNode } from "react";
import { Icon, icons } from "@logicplanes/kaeso-ui";
import type { OverviewHours, OverviewUsed } from "~/api/generated/types";
import { joinList } from "~/format/labels";
import { t } from "~/i18n";
import { RouterLink } from "~/shell/router-link";
import { names, useRoom } from "~/kaeso/tiles/drawing";
import { amount, marksOf, type Clock, type Figure } from "./dial";
import type { Write } from "./dial-art";

export interface HourRow {
  id: string;
  label: string;
  mark: ReactNode;
  href: string;
  so_far: OverviewUsed;
  hours: OverviewHours;
}

const ROW = 40;
const ON_PHONE = 6;
const at = (hours: OverviewHours, figure: Figure, h: number) => Number(hours[figure]?.[h] ?? 0);

/** One row's day, an hour a field: the fuller the busier, red as much of it as failed. */
function Fields({
  row,
  figure,
  count,
  last,
  hour,
  onHour,
  className,
}: {
  row: HourRow;
  figure: Figure;
  /** How many hours the day has. */
  count: number;
  last: number;
  hour: number | null;
  onHour: (h: number | null) => void;
  className: string;
}) {
  const most = Math.max(...(row.hours[figure] ?? []).map(Number), 1e-9);
  return (
    <span aria-hidden className={names("today-hours", className)} style={{ gridTemplateColumns: `repeat(${count}, minmax(0, 1fr))` }}>
      {Array.from({ length: count }, (_, h) => {
        const value = at(row.hours, figure, h);
        const requests = at(row.hours, "requests", h);
        const failed = at(row.hours, "errors", h);
        const bad = value <= 0 ? 0 : figure === "errors" ? 1 : requests ? Math.min(1, failed / requests) : 0;
        const deep = Math.round(80 * (value / most) ** 1.3);
        // A sliver would not be seen, so what failed takes an eighth of the field at least.
        const red = bad > 0 ? Math.max(12, bad * 100) : 0;
        return (
          <span
            key={h}
            onPointerEnter={() => onHour(h)}
            className="relative block overflow-hidden rounded-cell bg-fill-2 opacity-motion"
            style={{ opacity: (hour === null || hour === h ? 1 : 0.4) * (h > last ? 0.5 : 1) }}
          >
            {value > 0 && (
              <>
                <span
                  className="absolute inset-x-0 top-0"
                  style={{ bottom: `${red}%`, background: `color-mix(in oklab, var(--tile-line) ${deep}%, var(--tile-area))` }}
                />
                {red > 0 && (
                  <span className="absolute inset-x-0 bottom-0" style={{ height: `${red}%`, background: "var(--k-danger)", opacity: failed > 1 ? 1 : 0.5 }} />
                )}
              </>
            )}
          </span>
        );
      })}
    </span>
  );
}

export interface HoursTileProps {
  title: string;
  /** Whether it has the whole width of a phone's board: each name then stands over its hours. */
  phone: boolean;
  rows: readonly HourRow[];
  /** How many there are, also those the gateway left out. */
  total: number;
  /** Where all of them are. */
  all: string;
  /** Whether what there is isn't known yet, so no rows don't mean that there is nothing. */
  waits?: boolean;
  figure: Figure;
  write: Write;
  clock: Clock;
  hour: number | null;
  onHour: (h: number | null) => void;
}

/** Each project's or model's day hour by hour, as many as have room; the rest in one line. */
export function HoursTile({ title, phone, rows, total, all, waits, figure, write, clock, hour, onHour }: HoursTileProps) {
  const n = clock.times.length - 1;
  const [count, last] = [Math.ceil(n / 4), Math.floor(clock.now / 4)];
  const [room, { width, height }] = useRoom<HTMLDivElement>();
  const sorted = [...rows].sort((a, b) => amount(b.so_far, figure) - amount(a.so_far, figure) || b.so_far.requests - a.so_far.requests);
  const fits = phone ? ON_PHONE : Math.max(1, Math.floor(height / ROW));
  const shown = total > fits ? sorted.slice(0, Math.max(1, fits - 1)) : sorted;
  const rest = sorted.slice(shown.length);
  const more = total - shown.length;
  const valueOf = (r: HourRow) => (hour === null ? amount(r.so_far, figure) : at(r.hours, figure, hour));
  const said = (v: number) => (v > 0 ? write(v) : "–");
  // As wide as most names, and never so wide that the hours would be slivers.
  const columns = phone
    ? undefined
    : { gridTemplateColumns: `${Math.max(112, Math.min(width > 640 ? 208 : 176, Math.round(width * 0.55 - 105)))}px minmax(0, 1fr) 64px` };
  const pressed = "cursor-pointer rounded-item px-12 text-start transition-control hover:bg-fill-2 focus-ring-inset";
  return (
    <section className="tiles-blue flex min-h-0 min-w-0 flex-col rounded-panel bg-fill-1 px-8 pt-14 pb-8" style={{ gridArea: "hours" }}>
      <h2 className="sr-only">{title}</h2>
      {!rows.length && !waits && <p className="px-12 text-body text-fg">{t("kaeso.today.nothingYet", "Nothing has come in yet today")}</p>}
      {!phone && rows.length > 0 && (
        <div aria-hidden className="grid items-center gap-x-16 px-12 text-small text-fg-secondary tabular" style={columns}>
          <span />
          <span className="relative h-lh">
            {marksOf(clock).map(({ at, hour }) => (
              <span key={at} className="absolute" style={{ left: `${(at / n) * 100}%` }}>
                {hour}
              </span>
            ))}
          </span>
          <span className="text-end whitespace-nowrap">
            {hour === null
              ? t("kaeso.today.todayColumn", "today")
              : `${clock.times[hour * 4]?.slice(0, 2)}–${clock.times[Math.min(n, hour * 4 + 4)]?.slice(0, 2)}`}
          </span>
        </div>
      )}
      <div ref={room} className="mt-4 flex min-h-0 flex-1 flex-col" onPointerLeave={() => onHour(null)}>
        {width > 0 &&
          shown.map((r) => {
            const label = (
              <span className="flex min-w-0 items-center gap-8">
                {r.mark}
                <span className="truncate text-body font-medium text-fg">{r.label}</span>
              </span>
            );
            const value = <span className="text-end text-body text-fg tabular">{said(valueOf(r))}</span>;
            const fields = (
              <Fields
                row={r}
                figure={figure}
                count={count}
                last={last}
                hour={hour}
                onHour={onHour}
                className={phone ? "mt-6 h-20" : "h-3/5 max-h-48 min-h-28 self-center"}
              />
            );
            return phone ? (
              <RouterLink key={r.id} href={r.href} className={names(pressed, "block py-8")}>
                <span className="flex items-center justify-between gap-12">
                  {label}
                  {value}
                </span>
                {fields}
              </RouterLink>
            ) : (
              <RouterLink key={r.id} href={r.href} className={names(pressed, "grid min-h-0 flex-1 items-center gap-x-16")} style={columns}>
                {label}
                {fields}
                {value}
              </RouterLink>
            );
          })}
        {width > 0 && more > 0 && (
          <RouterLink
            href={all}
            className={names(pressed, phone ? "h-44" : "h-36", "grid shrink-0 items-center gap-x-16 text-body text-fg-secondary")}
            style={columns ?? { gridTemplateColumns: "1fr auto" }}
          >
            <span className="flex items-center gap-8">
              {t("kaeso.today.moreRows", "{count, plural, other {# more}}", { count: more })}
              <Icon icon={icons.chevronRight} size="sm" />
            </span>
            {!phone && <span className="truncate">{joinList(rest.map((r) => r.label))}</span>}
            <span className="text-end text-fg tabular">{rest.length === more ? said(rest.reduce((a, r) => a + valueOf(r), 0)) : ""}</span>
          </RouterLink>
        )}
      </div>
    </section>
  );
}
