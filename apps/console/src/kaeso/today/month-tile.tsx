import { useState } from "react";
import { Link } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import type { OverviewMonth } from "~/api/generated/types";
import { moneyIn, type Money } from "~/format/currency";
import { dayFormat } from "~/format/period";
import { joinClauses } from "~/format/labels";
import { t } from "~/i18n";
import { RouterLink } from "~/shell/router-link";
import { AREA, LINE, names, useRoom } from "~/kaeso/tiles/drawing";
import { lengthOf } from "./lengths";
import { monthOf } from "./month";
import { wholeMoney } from "./whole-money";

const monthName = dayFormat({ month: "long" });
const dayOfMonth = dayFormat({ day: "numeric", month: "long" });
const HEAD = 36;
// The stair stands over the tile's round corners, which would cut its first steps.
const FOOT = 12;

export interface MonthTileProps {
  month: OverviewMonth;
  /** The organization's currency, in which the month is. */
  currency: string;
  money: Money;
  showCost: boolean;
  /** How much of today is over, from 0 to 1. */
  dayOver: number;
  /** The requests or costs behind it. */
  href: string;
  /** Where a budget is set, for who may. */
  setBudget: string | undefined;
}

/** The month as a stair that fills the tile, whose ceiling is the budget: what is used, and where it leads. */
export function MonthTile({ month, currency, money, showCost, dayOver, href, setBudget }: MonthTileProps) {
  const [room, { width, height }] = useRoom<HTMLElement>();
  const [pointed, setPointed] = useState<number | null>(null);
  const m = monthOf(month, showCost, dayOver, currency);
  // The pointer rests while the answer changes: a new month has one day, and without a forecast it ends today.
  const at = pointed !== null && pointed < m.sums.length ? pointed : null;
  const today = month.days.at(-1)!.day;
  const dayAt = (i: number) => dayOfMonth(`${today.slice(0, 8)}${String(m.first + i).padStart(2, "0")}`);
  const write = (v: number) => (showCost ? money.period(v.toFixed(8)) : formatNumber(Math.round(v)));
  const any = m.used > 0;
  // Without a forecast the days to come stay empty, but keep their room.
  const count = new Date(Date.UTC(Number(today.slice(0, 4)), Number(today.slice(5, 7)), 0)).getUTCDate() - m.first + 1;
  const x = (i: number) => Math.round((i / count) * width);
  const y = (v: number) => height - FOOT - Math.round((v / m.top) * (height - HEAD - FOOT));
  const stairs = (from: number, to: number) =>
    m.sums
      .slice(from, to)
      .map((v, i) => `${i ? "L" : "M"}${x(from + i)} ${y(v) + 0.5}H${x(from + i + 1)}`)
      .join("");
  const ceiling = m.budget === undefined ? 0 : y(m.budget) + 0.5;
  const shown = at === null || !any ? m.used : m.sums[at]!;
  const name = monthName(today);
  const says =
    at === null || !any
      ? showCost
        ? t("kaeso.today.month.in", "in {month}", { month: name })
        : t("kaeso.today.month.requests", "requests in {month}", { month: name })
      : at < m.past
        ? t("kaeso.today.month.until", "until {day}", { day: dayAt(at) })
        : t("kaeso.today.month.expectedOn", "expected on {day}", { day: dayAt(at) });
  const expected = m.end === undefined ? undefined : t("kaeso.today.month.expected", "{amount} expected", { amount: write(m.end) });
  const top = any ? Math.max(52, ceiling + 14) : 18;
  // In its own currency, which stays when the organization's changes.
  const set = showCost ? month.budget : undefined;
  const budget = set ? t("kaeso.today.month.budget", "Budget {amount}", { amount: wholeMoney(moneyIn(set.currency), set.amount) }) : undefined;
  // Where the stair would come nearer than 12px to the last line of words, that stands beside the budget's, if
  // both have room there and 12px between them.
  const wide = lengthOf(expected);
  const beside = lengthOf(budget ?? (setBudget && t("kaeso.today.month.setBudget", "Set a budget")));
  const step = Math.min(m.sums.length - 1, Math.floor(((32 + wide) / width) * count) || 0);
  const crossed = any && y(m.sums[step]!) < top + 84;
  const above = crossed && !m.gone && m.lastsUntil === undefined && wide + beside + 52 <= width;
  return (
    <section
      ref={room}
      className={names("tiles-blue relative min-h-88 min-w-0 overflow-hidden rounded-panel bg-fill-1", any && "today-month")}
      style={{ gridArea: "month" }}
    >
      <RouterLink
        href={href}
        className="absolute inset-0 cursor-pointer rounded-panel focus-ring-inset"
        aria-label={joinClauses(
          `${write(m.used)} ${showCost ? t("kaeso.today.month.in", "in {month}", { month: name }) : t("kaeso.today.month.requests", "requests in {month}", { month: name })}`,
          expected,
          budget,
        )}
        onPointerMove={(e) => {
          const box = e.currentTarget.getBoundingClientRect();
          setPointed(Math.max(0, Math.min(m.sums.length - 1, Math.floor(((e.clientX - box.x) / box.width) * count))));
        }}
        onPointerLeave={() => setPointed(null)}
      />
      {width > 0 && (
        <svg width={width} height={height} className="pointer-events-none absolute inset-0 block" aria-hidden>
          {any && (
            <>
              <path d={`${stairs(0, m.past)}V${height}H0Z`} fill={AREA} />
              <path d={stairs(0, m.past)} fill="none" stroke={LINE} strokeWidth={2} strokeLinejoin="round" />
              {m.sums.length > m.past && (
                <>
                  <path d={`${stairs(m.past, m.sums.length)}V${height}H${x(m.past)}Z`} fill="var(--today-usual)" opacity={0.35} />
                  <path d={stairs(m.past, m.sums.length)} fill="none" stroke="var(--today-line)" />
                </>
              )}
              {at !== null && (
                <rect x={x(at)} y={y(m.sums[at]!)} width={x(at + 1) - x(at)} height={height} fill={at < m.past ? LINE : "var(--today-line)"} opacity={0.55} />
              )}
            </>
          )}
          {m.budget !== undefined && (
            <path
              d={`M20 ${ceiling}H${width - 20}`}
              stroke={m.gone || m.lastsUntil ? "var(--k-warning)" : "var(--today-line)"}
              strokeDasharray="1 3"
              pathLength={Math.round((width - 41) / 4) * 4 + 1}
            />
          )}
        </svg>
      )}
      <span className="pointer-events-none absolute top-14 right-20 left-20 flex justify-end gap-12 text-small text-fg-secondary tabular">
        {m.gone && <span className="mr-auto text-warning-text">{t("kaeso.today.month.gone", "Used up")}</span>}
        {m.lastsUntil !== undefined && (
          <span className="mr-auto text-warning-text">
            {m.lastsUntil === Number(today.slice(8))
              ? t("kaeso.today.month.lastsToday", "Lasts until today")
              : t("kaeso.today.month.lasts", "Lasts until {day}", { day: dayOfMonth(`${today.slice(0, 8)}${String(m.lastsUntil).padStart(2, "0")}`) })}
          </span>
        )}
        {above && <span className="mr-auto">{expected}</span>}
        {budget && <span>{budget}</span>}
        {!budget && setBudget && (
          <span className="pointer-events-auto">
            <Link href={setBudget} className="tap-target -my-4 inline-block py-4">
              {t("kaeso.today.month.setBudget", "Set a budget")}
            </Link>
          </span>
        )}
      </span>
      <span className="pointer-events-none absolute left-20 block" style={{ top }}>
        <span className="block text-metric text-fg tabular">{write(shown)}</span>
        <span className="mt-4 block text-body text-fg">{says}</span>
        {any && !crossed && expected && <span className="block text-body text-fg-secondary tabular">{expected}</span>}
      </span>
    </section>
  );
}
