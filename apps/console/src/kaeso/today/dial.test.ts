import { describe, expect, it } from "vitest";
import type { OverviewToday, OverviewUsed } from "~/api/generated/types";
import { byHour, dialOf, fitted, handAt, highest, polar, quarterOf, quarterUnder, timeAt, timeOf } from "./dial";

const used = (requests: number, errors = 0, cost: string | null = "0.5"): OverviewUsed => ({ requests, errors, tokens: requests * 10, cost });
const today = (quarters: OverviewUsed[], usual?: OverviewUsed[] | null): OverviewToday =>
  ({
    day: "2026-10-15",
    so_far: used(
      quarters.reduce((a, q) => a + q.requests, 0),
      3,
    ),
    quarters,
    usual: usual === undefined ? null : { basis: usual ? "weekday" : "week", days: [], by_now: used(40), whole_day: used(90), quarters: usual },
  }) as unknown as OverviewToday;

describe("a day as a dial", () => {
  it("has ninety-six quarters whatever has come yet, and says what is usual by now rather than adding it up", () => {
    const x = dialOf(today([used(4, 1), used(8)], Array<OverviewUsed>(96).fill(used(1))), "requests");
    expect([x.was.length, x.was.slice(0, 3), x.bad.slice(0, 2)]).toEqual([96, [4, 8, 0], [1, 0]]);
    expect([x.total, x.usually, x.drawn]).toEqual([12, 40, true]);
  });

  it("draws no usual day where the days differ too much, but still says how many there usually are", () => {
    const x = dialOf(today([used(4)], null), "cost");
    expect([x.usually, x.drawn, highest(x)]).toEqual([0.5, false, 0.5]);
    expect(x.bad.every((v) => v === 0)).toBe(true);
    expect(dialOf(today([used(4)]), "requests").usually).toBeUndefined();
  });

  it("keeps few failures small beside a day's requests", () => {
    const x = dialOf(today([used(40, 3)], Array<OverviewUsed>(96).fill(used(80))), "errors");
    expect(highest(x)).toBe(20);
    expect(highest(byHour(x))).toBe(80);
  });

  it("tells the quarter hour of a moment and of a pointer, midnight on top", () => {
    expect(quarterOf("2026-10-15T14:20:00Z")).toBeCloseTo(57.33, 1);
    expect([quarterUnder(1, -80, 50, 100), quarterUnder(80, 1, 50, 100), quarterUnder(-1, 80, 50, 100)]).toEqual([0, 24, 48]);
    expect([quarterUnder(0, -10, 50, 100), quarterUnder(0, -130, 50, 100)]).toEqual([undefined, undefined]);
  });

  it("says every minute of a day as the clock does", () => {
    for (let m = 0; m < 1440; m++) {
      const time = new Date(Date.UTC(2026, 9, 15, 0, m)).toISOString();
      expect(timeOf(quarterOf(time))).toBe(time.slice(11, 16));
    }
  });

  it("is as large as its own outline allows and stays inside the room", () => {
    const night = dialOf(today(Array.from({ length: 96 }, (_, i) => used(i < 48 ? 10 : 1))), "requests");
    const { size, left, top } = fitted(night, 0.5, 400, 300);
    expect(size).toBeGreaterThanOrEqual(300);
    expect(top).toBeGreaterThanOrEqual(-size / 4);
    expect(left).toBeLessThan(200);
  });

  it("writes the time beside its hand on no stroke, whatever the time and the day", () => {
    const shapes: Record<string, (i: number) => number> = {
      even: () => 20,
      spikes: (i) => (i % 5 === 0 ? 60 : 8),
      noon: (i) => 5 + 50 * Math.max(0, Math.sin(((i - 24) / 48) * Math.PI)),
      night: (i) => (i < 12 || i > 84 ? 40 : 6),
      one: (i) => (i === 3 ? 90 : 4),
    };
    const inner = 0.54;
    for (const [name, shape] of Object.entries(shapes))
      for (let now = 0; now < 96; now += 1.5) {
        const quarters = Array.from({ length: Math.floor(now) + 1 }, (_, i) => used(Math.round(shape(i) * 1.1)));
        const x = dialOf(
          today(
            quarters,
            Array.from({ length: 96 }, (_, i) => used(Math.round(shape(i)))),
          ),
          "requests",
        );
        const time = timeAt(handAt(x, now, inner), now);
        const hit = x.was.some((v, i) =>
          Array.from({ length: 14 }, (_, k) => inner + (k / 13) * (Math.max(v, x.usual[i] ?? 0) / highest(x)) * (1 - inner)).some((radius) => {
            const [px, py] = polar(0, radius, i + 0.5);
            return px > time.from && px < time.to && py > time.top && py < time.bottom;
          }),
        );
        expect(hit, `${name} at ${now / 4} o'clock`).toBe(false);
      }
  });

  it("counts a cost nobody may see as none", () => {
    expect(dialOf(today([used(4, 0, null)]), "cost").total).toBeGreaterThanOrEqual(0);
    expect(dialOf(today([used(4, 0, null)]), "cost").was[0]).toBe(0);
  });
});
