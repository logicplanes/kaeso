import { useEffect, useRef, useState, type KeyboardEvent, type MouseEvent } from "react";
import { colorsOf, LABEL, LINE, names, useRoom } from "./drawing";
import { wide } from "./word-width";

export interface TilesStripStep {
  label: string;
  name: string;
  value: number;
  before?: number | undefined;
  partial?: boolean | undefined;
  /** Begins a year, whose label stays when others have no room. */
  opens?: boolean | undefined;
}

export interface TilesStripProps {
  steps: readonly TilesStripStep[];
  formatValue: (v: number) => string;
  held?: number | null | undefined;
  onPoint: (step: number | null) => void;
  onHold: (step: number | null) => void;
  worse?: boolean | undefined;
  "aria-label": string;
  className?: string | undefined;
}

const PLOT = 64;
const AXIS_ROOM = 22;
const WIDEST = 4;
const LEAST = 1.5;

const APART = 20;

/**
 * Which steps carry their label: as many as have room, evenly, the last always among them. Where only some steps have one, such as
 * the first of each month, those are thinned out so that a year keeps its own.
 */
export function labelsFor(steps: readonly TilesStripStep[], each: number): number[] {
  const named = steps.flatMap((s, i) => (s.label ? [i] : []));
  if (!named.length || each <= 0) return [];
  const room = Math.max(...named.map((i) => wide(steps[i]!.label, 12))) + APART;
  if (named.length === steps.length) {
    const every = Math.max(1, Math.ceil(room / each));
    return named.filter((i) => (steps.length - 1 - i) % every === 0);
  }
  const year = Math.max(
    0,
    named.findIndex((i) => steps[i]!.opens),
  );
  const thinned = [1, 2, 3, 6, 12].map((every) => named.filter((_, k) => (k - year) % every === 0));
  return thinned.find((some) => some.every((i, k) => k === 0 || (i - some[k - 1]!) * each >= room)) ?? named.slice(year, year + 1);
}

/** The period under a board of `Tiles`, a bar for each step: pointing at one shows the board at that step, pressing holds it there. */
export function TilesStrip({ steps, formatValue, held = null, onPoint, onHold, worse = false, className, "aria-label": ariaLabel }: TilesStripProps) {
  const [box, { width }] = useRoom<HTMLDivElement>();
  const [pointed, setPointed] = useState<number | null>(null);
  // What the last press asked for: a quick second one may come before the page is drawn with it.
  const asked = useRef(held);
  useEffect(() => {
    asked.current = held;
  }, [held]);
  const hold = (step: number | null) => {
    asked.current = step === asked.current ? null : step;
    onHold(asked.current);
  };
  const count = steps.length;
  const each = count ? width / count : 0;
  const bar = Math.max(1, Math.min(WIDEST, Math.round(each * 0.4)));
  const most = Math.max(...steps.flatMap((s) => [s.value, s.before ?? 0]), 0) || 1;
  const middle = (i: number) => i * each + each / 2;
  const left = (i: number) => Math.round(middle(i) - bar / 2);
  // The pointer rests while the answer changes: at midnight a day of 24 hours is one of a single hour.
  const now = pointed !== null && pointed < count ? pointed : held;
  const said = now ?? count - 1;
  const point = (step: number | null) => {
    if (step === pointed) return;
    setPointed(step);
    onPoint(step);
  };
  const under = (e: MouseEvent<Element>) => {
    const from = e.currentTarget.getBoundingClientRect().left;
    return Math.max(0, Math.min(count - 1, Math.floor((e.clientX - from) / each)));
  };
  const onKeyDown = (e: KeyboardEvent) => {
    const to = { ArrowRight: said + 1, ArrowUp: said + 1, ArrowLeft: said - 1, ArrowDown: said - 1, Home: 0, End: count - 1 }[e.key];
    if (to !== undefined) point(Math.max(0, Math.min(count - 1, to)));
    else if (e.key === "Enter" || e.key === " ") hold(said);
    else if (e.key === "Escape" && now !== null) {
      point(null);
      hold(null);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  };
  const labelled = labelsFor(steps, each);
  if (count === 0) return null;
  const step = steps[said]!;
  return (
    <div className={names("min-w-0", colorsOf(worse), className)}>
      <div
        ref={box}
        role="slider"
        tabIndex={0}
        aria-label={ariaLabel}
        aria-valuemin={1}
        aria-valuemax={count}
        aria-valuenow={said + 1}
        aria-valuetext={`${step.name}: ${formatValue(step.value)}`}
        className="cursor-pointer touch-pan-y touch-pinch-zoom rounded-well focus-ring"
        style={{ height: PLOT + AXIS_ROOM }}
        onPointerMove={(e) => point(under(e))}
        onPointerLeave={() => point(null)}
        // By where it is, not by what was pointed at: a finger has pointed at nothing before it taps.
        onClick={(e) => hold(under(e))}
        onKeyDown={onKeyDown}
        onBlur={() => point(null)}
      >
        {width > 0 && (
          <svg width={width} height={PLOT + AXIS_ROOM} className="block overflow-visible text-fg-secondary" aria-hidden>
            {steps.map((s, i) => {
              const h = s.value > 0 ? Math.max(LEAST, (s.value / most) * PLOT) : 0;
              const reach = Math.min(5, each / 3);
              return (
                <g key={i}>
                  <rect
                    data-step=""
                    x={left(i)}
                    y={PLOT - h}
                    width={bar}
                    height={h}
                    rx={bar / 2}
                    fill={LINE}
                    className="opacity-motion"
                    opacity={now === i ? 1 : now !== null ? 0.35 : s.partial ? 0.45 : 1}
                  />
                  {!!s.before && each > 7 && (
                    <rect
                      data-before=""
                      x={left(i) - reach}
                      y={Math.round(PLOT - (s.before / most) * PLOT)}
                      width={bar + 2 * reach}
                      height={1}
                      fill="currentColor"
                      opacity={0.7}
                    />
                  )}
                </g>
              );
            })}
            <line x2={width} y1={PLOT + 0.5} y2={PLOT + 0.5} stroke="var(--k-line)" strokeWidth={1} />
            {held !== null && <circle cx={middle(held)} cy={PLOT + 5} r={2} fill="currentColor" className="text-fg" />}
            {labelled.map((i) => {
              const half = wide(steps[i]!.label, 12) / 2;
              const at = middle(i);
              const end = at + half > width;
              const start = at - half < 0;
              return (
                <text key={i} x={end ? width : start ? 0 : at} y={PLOT + 19} textAnchor={end ? "end" : start ? "start" : "middle"} {...LABEL}>
                  {steps[i]!.label}
                </text>
              );
            })}
          </svg>
        )}
      </div>
    </div>
  );
}
