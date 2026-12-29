import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { VisuallyHidden } from "@logicplanes/kaeso-ui";
import { formatNumber, formatPercent, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { Money } from "~/format/currency";
import { joinClauses } from "~/format/labels";
import { t } from "~/i18n";
import { LINE, names, useRoom } from "~/kaeso/tiles/drawing";
import { byHour, fitted, handAt, highest, polar, quarterUnder, QUARTERS, timeAt, timeOf, usualLine, type Dial, type Figure } from "./dial";

const USUAL = "var(--today-usual)";
const QUIET = "var(--today-line)";
const FAILED = "var(--k-danger)";
const INNER = 0.54;
const GLIDE = 240;

export type Write = (value: number) => string;
export const writeIn = (figure: Figure, money: Money): Write =>
  figure === "cost" ? (v) => money.period(v.toFixed(8)) : figure === "tokens" ? (v) => formatTokens(Math.round(v)) : (v) => formatNumber(Math.round(v));

export function figureToday(figure: Figure): string {
  switch (figure) {
    case "requests":
      return t("kaeso.today.requests", "requests today");
    case "cost":
      return t("kaeso.today.cost", "cost today");
    case "errors":
      return t("kaeso.today.errors", "failed today");
    case "tokens":
      return t("kaeso.today.tokens", "tokens today");
  }
}

/** So much against a usual day by now; a twentieth more or less is what a day does by itself. */
export function beside(total: number, usually: number): string {
  if (usually <= 0) return total > 0 ? t("kaeso.today.usuallyNone", "usually none") : t("kaeso.today.asUsual", "as usual");
  const ratio = total / usually - 1;
  if (Math.abs(ratio) < 0.05) return t("kaeso.today.asUsual", "as usual");
  const percent = formatPercent(Math.abs(ratio), 0);
  return ratio > 0 ? t("kaeso.today.more", "{percent} more than usual", { percent }) : t("kaeso.today.less", "{percent} less than usual", { percent });
}

const clockAt = (quarter: number) => `${String(Math.floor(quarter / 4) % 24).padStart(2, "0")}:${String((quarter % 4) * 15).padStart(2, "0")}`;

/** Values that move to their new place from where they are. */
function useGlide(target: readonly number[]): readonly number[] {
  const [now, setNow] = useState(target);
  const current = useRef(target);
  const key = target.map((v) => v.toFixed(4)).join();
  useEffect(() => {
    const to = key.split(",").map(Number);
    const from = current.current;
    const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const begun = performance.now();
    let frame = requestAnimationFrame(function step(at) {
      const x = still ? 1 : Math.min(1, (at - begun) / GLIDE);
      const eased = x < 0.5 ? 8 * x ** 4 : 1 - (-2 * x + 2) ** 4 / 2;
      const next = to.map((v, i) => from[i]! + (v - from[i]!) * eased);
      current.current = next;
      setNow(next);
      if (x < 1) frame = requestAnimationFrame(step);
    });
    return () => cancelAnimationFrame(frame);
  }, [key]);
  return now;
}

/** A day as fine strokes, midnight on top: blue what was, its outer end red by as much as failed. What has not come yet is drawn as it usually is, and faint. */
function Strokes({
  x,
  size,
  inner,
  now,
  thick,
  lit,
}: {
  x: Dial;
  size: number;
  inner: number;
  now: number;
  thick: number;
  lit?: ((i: number) => boolean) | undefined;
}) {
  const n = x.was.length;
  const center = size / 2;
  const max = highest(x);
  const last = Math.floor(now);
  const glide = useGlide([...x.was, ...x.bad, ...x.usual].map((v) => v / max));
  const out = (v: number) => inner + v * (center - inner);
  const half = thick / 2;
  const stroke = (i: number, from: number, to: number, color: string) => {
    const [x1, y1] = polar(center, from + half, i + 0.5, n);
    const [x2, y2] = polar(center, Math.max(from + half + 0.01, to - half), i + 0.5, n);
    return <line x1={x1} y1={y1} x2={x2} y2={y2} stroke={color} strokeWidth={thick} strokeLinecap="round" />;
  };
  return (
    <g>
      {x.was.map((_, i) => {
        const whole = out(glide[i]!);
        const good = out(glide[i]! - glide[n + i]!);
        const failed = x.bad[i]! > 0;
        const seen = good - inner > thick;
        return (
          <g key={i} className="opacity-motion" opacity={!lit || lit(i) ? 1 : 0.28}>
            {i > last ? (
              stroke(i, inner, out(glide[2 * n + i]!), USUAL)
            ) : (
              <>
                {seen && stroke(i, inner, good - (failed ? 1.5 : 0), LINE)}
                {!seen && !failed && stroke(i, inner, inner, USUAL)}
                {failed && stroke(i, seen ? good : inner, whole, FAILED)}
              </>
            )}
          </g>
        );
      })}
    </g>
  );
}

/** The same day for whoever can't see the drawing: hour by hour, in words and figures. */
function HourTable({ x, figure, write, now }: { x: Dial; figure: Figure; write: Write; now: number }) {
  const h = byHour(x);
  const last = Math.floor(now / 4);
  const failures = figure === "requests";
  return (
    <VisuallyHidden>
      <table>
        <caption>{t("kaeso.today.hourly", "{figure}, hour by hour", { figure: figureToday(figure) })}</caption>
        <thead>
          <tr>
            <th scope="col">{t("kaeso.today.hour", "Hour")}</th>
            <th scope="col">{t("kaeso.today.today", "Today")}</th>
            {failures && <th scope="col">{t("kaeso.today.failed", "Failed")}</th>}
            {x.drawn && <th scope="col">{t("kaeso.today.usually", "Usually")}</th>}
          </tr>
        </thead>
        <tbody>
          {h.was.map((v, i) => (
            <tr key={i}>
              <th scope="row">{clockAt(i * 4)}</th>
              <td>{i > last ? t("kaeso.today.toCome", "still to come") : write(v)}</td>
              {failures && <td>{i > last ? "" : formatNumber(h.bad[i]!)}</td>}
              {x.drawn && <td>{write(h.usual[i]!)}</td>}
            </tr>
          ))}
        </tbody>
      </table>
    </VisuallyHidden>
  );
}

export interface BigDialProps {
  x: Dial;
  figure: Figure;
  write: Write;
  /** How far the day is, in quarters of an hour. */
  now: number;
  /** What a usual day is called, such as "A usual Monday". */
  usualDay: string;
  /** The hour pointed at anywhere on the page. */
  hour: number | null;
  onHour: (hour: number | null) => void;
}

/** Today as a dial of quarter hours, as large as its tile allows; pointing or the arrow keys tell one of them. */
export function BigDial({ x, figure, write, now, usualDay, hour, onHour }: BigDialProps) {
  const [room, { width, height }] = useRoom<HTMLDivElement>();
  const [quarter, setQuarter] = useState<number | null>(null);
  const narrow = width < 420;
  const { size, left, top } = fitted(x, INNER, Math.max(1, width - (narrow ? 48 : 96)), Math.max(1, height - 56), now);
  const center = size / 2;
  const inner = Math.round(center * INNER);
  const last = Math.floor(now);
  const point = (q: number | null) => {
    setQuarter(q);
    onHour(q === null ? null : Math.floor(q / 4));
  };
  const under = (e: PointerEvent<SVGSVGElement>) => {
    const box = e.currentTarget.getBoundingClientRect();
    point(quarterUnder(e.clientX - box.x - box.width / 2, e.clientY - box.y - box.height / 2, inner, center) ?? null);
  };
  const onKeyDown = (e: KeyboardEvent) => {
    const step = { ArrowRight: 1, ArrowUp: 1, ArrowLeft: -1, ArrowDown: -1 }[e.key];
    if (step) point(((quarter ?? last) + step + QUARTERS) % QUARTERS);
    else if (e.key === "Home") point(0);
    else if (e.key === "End") point(QUARTERS - 1);
    else if (e.key === "Escape" && quarter !== null) point(null);
    else return;
    e.preventDefault();
  };
  const end = handAt(x, now, INNER);
  const [hand, foot] = [polar(center, end * center, now), polar(center, end * center - 20, now)];
  const time = timeAt(end, now);
  const coming = quarter !== null && quarter > last;
  const usual = quarter === null ? 0 : x.usual[quarter]!;
  const shown = quarter === null ? x.total : coming ? usual : x.was[quarter]!;
  const failed = quarter === null || coming ? 0 : x.bad[quarter]!;
  const against = x.usually === undefined ? undefined : beside(x.total, x.usually);
  const says =
    quarter === null
      ? (against ?? (x.total > 0 ? t("kaeso.today.firstDays", "the first days") : t("kaeso.today.untilNow", "until now")))
      : coming
        ? t("kaeso.today.usuallyThen", "usually")
        : figure === "requests" && failed > 0
          ? t("kaeso.today.failedThen", "{count} failed", { count: formatNumber(failed) })
          : x.drawn
            ? t("kaeso.today.usuallySo", "usually {amount}", { amount: write(usual) })
            : "";
  return (
    <div ref={room} className="absolute inset-0">
      {width > 0 && (
        <div className="absolute" style={{ width: size, height: size, left: left + (narrow ? 24 : 48), top: top + 28 }}>
          <svg
            width={size}
            height={size}
            className="block touch-pan-y overflow-visible outline-none"
            role="slider"
            tabIndex={0}
            aria-label={figureToday(figure)}
            aria-valuemin={0}
            aria-valuemax={QUARTERS - 1}
            aria-valuenow={quarter ?? last}
            aria-valuetext={quarter === null ? joinClauses(write(x.total), against) : `${clockAt(quarter)}–${clockAt(quarter + 1)}: ${write(shown)}`}
            onPointerDown={under}
            onPointerMove={under}
            onPointerLeave={() => point(null)}
            onKeyDown={onKeyDown}
            onBlur={() => point(null)}
          >
            <circle cx={center} cy={center} r={center + 14} fill="transparent" />
            {x.drawn && (
              <path
                d={usualLine(center, inner, x)}
                fill="none"
                stroke={QUIET}
                strokeLinejoin="round"
                className="opacity-motion"
                opacity={hour === null ? 1 : 0.4}
              />
            )}
            <Strokes
              x={x}
              size={size}
              inner={inner}
              now={now}
              thick={size > 540 ? 4 : 3}
              lit={quarter !== null ? (i) => i === quarter : hour !== null ? (i) => Math.floor(i / 4) === hour : undefined}
            />
            <circle cx={center} cy={center} r={inner - 3.5} fill="none" stroke={USUAL} />
            <line x1={foot[0]} y1={foot[1]} x2={hand[0]} y2={hand[1]} stroke="var(--k-text)" strokeWidth={1.5} strokeLinecap="round" />
            <text
              x={center + time.x * center}
              y={center + time.y * center + 4.5}
              textAnchor={now > QUARTERS / 2 ? "end" : "start"}
              fontSize={13}
              fontWeight={500}
              fill="var(--k-text)"
              className="tabular"
            >
              {timeOf(now)}
            </text>
            {[0, 6, 12, 18].map((h) => {
              const [px, py] = polar(center, inner - 16, h, 24);
              return (
                <text key={h} x={px} y={py + 4} textAnchor="middle" fontSize={12} fill="var(--k-text-secondary)" className="tabular">
                  {String(h).padStart(2, "0")}
                </text>
              );
            })}
          </svg>
          <div className="pointer-events-none absolute inset-0 grid items-center justify-items-center text-center">
            <div>
              <div
                className="font-medium text-fg tabular"
                style={{ fontSize: Math.round(Math.min(80, Math.max(32, inner * 0.38))), lineHeight: 1, letterSpacing: "-0.045em" }}
              >
                {write(shown)}
              </div>
              <div className="mt-6 text-body text-fg">{quarter === null ? figureToday(figure) : `${clockAt(quarter)}–${clockAt(quarter + 1)}`}</div>
              <div className="text-body text-fg-secondary tabular">{says}</div>
            </div>
          </div>
        </div>
      )}
      <HourTable x={x} figure={figure} write={write} now={now} />
      {x.drawn && width > 0 && (
        <span
          className={names(
            "pointer-events-none absolute flex items-center gap-8 text-small text-fg-secondary",
            width < 500 ? "top-16 left-20" : "right-20 bottom-16",
          )}
        >
          <svg width={16} height={8} aria-hidden>
            <path d="M0 4.5H16" stroke={QUIET} />
          </svg>
          {usualDay}
        </span>
      )}
    </div>
  );
}

/** Another figure of the same day, an hour a stroke; pressed, it takes the large dial's place. */
export function SmallDial({ x, figure, write, now, area, onPress }: { x: Dial; figure: Figure; write: Write; now: number; area: string; onPress: () => void }) {
  const [room, { width, height }] = useRoom<HTMLSpanElement>();
  const hours = byHour(x);
  const { size, left, top } = fitted(hours, 0.44, Math.max(1, width), Math.max(1, height));
  return (
    <button
      type="button"
      className="tiles-blue today-small relative flex min-h-0 min-w-0 cursor-pointer items-stretch justify-between gap-12 overflow-hidden rounded-panel bg-fill-1 p-16 text-start transition-control hover:bg-fill-2 focus-ring-inset"
      style={{ gridArea: area }}
      onClick={onPress}
    >
      <span className="flex shrink-0 flex-col justify-end pb-2 pl-4 whitespace-nowrap">
        <span className="text-metric text-fg tabular">{write(x.total)}</span>
        <span className="mt-4 text-body text-fg">{figureToday(figure)}</span>
        {x.usually !== undefined && (
          <span className="text-body text-fg-secondary tabular">{t("kaeso.today.usuallySo", "usually {amount}", { amount: write(x.usually) })}</span>
        )}
      </span>
      <span ref={room} className="today-small-dial relative min-w-0 shrink" aria-hidden>
        {width > 0 && (
          <svg width={size} height={size} className="absolute block overflow-visible" style={{ left, top }}>
            <Strokes x={hours} size={size} inner={size * 0.22} now={now / 4} thick={2.5} />
          </svg>
        )}
      </span>
    </button>
  );
}
