import { describe, expect, it } from "vitest";
import type { OverviewToday, OverviewUsed } from "~/api/generated/types";
import { byHour, clockOf, dialOf, fitted, handAt, highest, marksOf, outlineOf, polar, quarterUnder, timeAt } from "./dial";

const used = (requests: number, errors = 0, cost: string | null = "0.5"): OverviewUsed => ({ requests, errors, tokens: requests * 10, cost });
const DAY = { day: "2026-10-15", starts_at: "2026-10-15T00:00:00Z", ends_at: "2026-10-16T00:00:00Z" };
const today = (quarters: OverviewUsed[], usual?: OverviewUsed[] | null, day = DAY): OverviewToday =>
  ({
    ...day,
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
    expect(clockOf(DAY, "2026-10-15T14:20:00Z", "UTC").now).toBeCloseTo(57.33, 1);
    expect([quarterUnder(1, -80, 50, 100), quarterUnder(80, 1, 50, 100), quarterUnder(-1, 80, 50, 100)]).toEqual([0, 24, 48]);
    expect([quarterUnder(0, -10, 50, 100), quarterUnder(0, -130, 50, 100)]).toEqual([undefined, undefined]);
  });

  it("says every minute of a day as the clock does", () => {
    for (let m = 0; m < 1440; m += 7) {
      const at = new Date(Date.UTC(2026, 9, 15, 0, m)).toISOString();
      const { time, now, times } = clockOf(DAY, at, "UTC");
      expect([time, times[Math.floor(now)]! <= time]).toEqual([at.slice(11, 16), true]);
    }
  });

  it("begins at the install's midnight in winter and in summer", () => {
    for (const [starts_at, ends_at, at] of [
      ["2026-01-14T23:00:00Z", "2026-01-15T23:00:00Z", "2026-01-14T23:30:00Z"],
      ["2026-07-14T22:00:00Z", "2026-07-15T22:00:00Z", "2026-07-14T22:30:00Z"],
    ] as const) {
      const clock = clockOf({ starts_at, ends_at }, at, "Europe/Berlin");
      expect([clock.now, clock.time, clock.times.length, clock.times[0], clock.times.at(-1)]).toEqual([2, "00:30", 97, "00:00", "00:00"]);
      expect(marksOf(clock)).toEqual([0, 24, 48, 72].map((at, i) => ({ at, hour: ["00", "06", "12", "18"][i] })));
    }
  });

  it("has an hour twice, or not at all, on the days the clocks change", () => {
    const autumn = { day: "2026-10-25", starts_at: "2026-10-24T22:00:00Z", ends_at: "2026-10-25T23:00:00Z" };
    const clock = clockOf(autumn, "2026-10-25T01:20:00Z", "Europe/Berlin");
    expect([clock.times.length, clock.time, clock.now]).toEqual([101, "02:20", 3 * 4 + 20 / 15]);
    expect(clock.times.filter((t) => t === "02:00")).toHaveLength(2);
    expect(marksOf(clock).map((m) => m.at)).toEqual([0, 28, 52, 76]);
    const x = dialOf(today([used(4)], Array<OverviewUsed>(100).fill(used(1)), autumn), "requests");
    expect([x.was.length, x.usual.length, byHour(x).was.length]).toEqual([100, 100, 25]);

    const spring = { starts_at: "2026-03-28T23:00:00Z", ends_at: "2026-03-29T22:00:00Z" };
    const short = clockOf(spring, "2026-03-29T01:10:00Z", "Europe/Berlin");
    expect([short.times.length, short.time, short.times.slice(7, 9)]).toEqual([93, "03:10", ["01:45", "03:00"]]);
    expect(marksOf(short).map((m) => m.at)).toEqual([0, 20, 44, 68]);

    // New York changes its clocks on other Sundays.
    const first = clockOf({ starts_at: "2026-11-01T04:00:00Z", ends_at: "2026-11-02T05:00:00Z" }, "2026-11-01T06:30:00Z", "America/New_York");
    expect([first.times.length, first.time, first.now, first.times.filter((t) => t === "01:30").length]).toEqual([101, "01:30", 10, 2]);
    const whole = clockOf({ starts_at: "2026-10-25T04:00:00Z", ends_at: "2026-10-26T04:00:00Z" }, "2026-10-25T04:00:00Z", "America/New_York");
    expect([whole.times.length, whole.time]).toEqual([97, "00:00"]);
  });

  it("reads the clocks of zones off the hour, past twelve and without a midnight", () => {
    const at = (starts_at: string, ends_at: string, zone: string) => clockOf({ starts_at, ends_at }, starts_at, zone);
    expect(at("2026-07-14T18:15:00Z", "2026-07-15T18:15:00Z", "Asia/Kathmandu").times.slice(0, 2)).toEqual(["00:00", "00:15"]);
    expect(at("2026-07-14T18:30:00Z", "2026-07-15T18:30:00Z", "Asia/Kolkata").times.slice(0, 2)).toEqual(["00:00", "00:15"]);
    expect(at("2026-07-14T10:00:00Z", "2026-07-15T10:00:00Z", "Pacific/Kiritimati").times[0]).toBe("00:00");
    const santiago = at("2026-09-06T04:00:00Z", "2026-09-07T03:00:00Z", "America/Santiago");
    expect([santiago.times.length, marksOf(santiago)[0]]).toEqual([93, { at: 0, hour: "01" }]);
  });

  /** Where a dial's outline ends in its room, and how far its middle is from the room's. */
  const standsIn = (outline: ReturnType<typeof outlineOf>, width: number, height: number, how?: Parameters<typeof fitted>[3]) => {
    const { size, left, top } = fitted(outline, width, height, how);
    const [xs, ys] = [outline.map((p) => left + size / 2 + (p[0] * size) / 2), outline.map((p) => top + size / 2 + (p[1] * size) / 2)];
    return {
      size,
      off: [left + size / 2 - width / 2, top + size / 2 - height / 2] as const,
      room: [Math.min(...xs), width - Math.max(...xs), Math.min(...ys), height - Math.max(...ys)] as const,
    };
  };
  /** A day so far, beside a usual one: most of it round noon, unless told otherwise. */
  const noon = (i: number) => 2 + (i > 30 && i < 66 ? 60 * Math.sin(((i - 30) / 36) * Math.PI) : 0);
  const day = (of: (i: number) => number, until = 96) =>
    dialOf(
      today(
        Array.from({ length: until }, (_, i) => used(Math.round(of(i) * (1 + (i % 3) / 9)))),
        Array.from({ length: 96 }, (_, i) => used(Math.round(of(i)))),
      ),
      "requests",
    );
  const usual = (x: ReturnType<typeof day>) => outlineOf({ ...x, was: x.usual }, 0.54);

  it("stands in the middle crosswise, with as much room over the drawing as under it, but at most so far from the middle", () => {
    for (const [width, height] of [
      [412, 406],
      [794, 400],
      [318, 336],
    ] as const)
      for (const of of [noon, (i: number) => 20 + (i % 7), (i: number) => (i < 12 || i > 84 ? 40 : 6)]) {
        const outline = usual(day(of));
        const [free, held] = [standsIn(outline, width, height), standsIn(outline, width, height, { lean: 20 })];
        expect(Math.abs(free.off[0])).toBeLessThanOrEqual(0.5);
        expect(Math.abs(free.room[2] - free.room[3])).toBeLessThanOrEqual(1);
        expect(Math.min(...free.room)).toBeLessThanOrEqual(3);
        expect(Math.abs(held.off[0])).toBeLessThanOrEqual(0.5);
        expect(Math.abs(held.off[1])).toBeLessThanOrEqual(20.5);
        expect(Math.min(...free.room, ...held.room)).toBeGreaterThanOrEqual(-1);
      }
  });

  it("stays where it is while the day goes on", () => {
    for (const of of [noon, (i: number) => 20 + (i % 7)]) {
      const places = [25, 49, 73].map((until) => {
        const x = day(of, until);
        return standsIn(outlineOf(x, 0.54), 412, 406, { lean: 45, level: usual(x) }).off;
      });
      for (const [x, y] of places) {
        expect(Math.abs(x - places[0]![0])).toBeLessThanOrEqual(1);
        expect(Math.abs(y - places[0]![1])).toBeLessThanOrEqual(2);
      }
    }
  });

  it("ends with its longest stroke where its room does, and keeps out of a corner that is taken", () => {
    const outline = outlineOf(
      day((i) => (i % 12 === 3 ? 40 : 4)),
      0.54,
    );
    expect(Math.abs(standsIn(outline, 200, 98, { end: true }).room[1])).toBeLessThanOrEqual(1);
    const taken = (x: number, y: number) => x < 160 && y < 60;
    const { size, left, top } = fitted(outline, 300, 300, { taken });
    expect(size).toBeLessThan(fitted(outline, 300, 300).size);
    expect(outline.some(([x, y]) => taken(left + size / 2 + (x * size) / 2, top + size / 2 + (y * size) / 2))).toBe(false);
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
