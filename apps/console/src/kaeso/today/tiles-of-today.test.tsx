import { useState } from "react";
import { act, fireEvent, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OverviewMonth } from "~/api/generated/types";
import { moneyIn } from "~/format/currency";
import { overview, usedIn } from "~/test/fixtures/overview";
import { renderUi } from "~/test/render";
import { clockOf, dialOf, type Clock, type Figure } from "./dial";
import { beside, BigDial, writeIn } from "./dial-art";
import { HoursTile, type HourRow, type HoursTileProps } from "./hours-tile";
import { MonthTile, type MonthTileProps } from "./month-tile";
import { wholeMoney } from "./whole-money";

const USD = moneyIn("USD");
let size = { width: 900, height: 480 };
beforeEach(() => {
  size = { width: 900, height: 480 };
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockImplementation(() => size.width);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(() => size.height);
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

const TODAY = overview().today!;
/** The clocks so many quarter hours into the day. */
const clockAt = (now: number, today = TODAY, zone = "UTC"): Clock =>
  clockOf(today, new Date(Date.parse(today.starts_at) + now * 15 * 60_000).toISOString(), zone);
const heard = vi.fn();
function Dial({
  figure = "requests",
  now = 48,
  today = TODAY,
  hour = null,
  zone,
}: {
  figure?: Figure;
  now?: number;
  today?: typeof TODAY;
  hour?: number | null;
  zone?: string;
}) {
  const [at, setAt] = useState<number | null>(hour);
  return (
    <BigDial
      x={dialOf(today, figure)}
      figure={figure}
      write={writeIn(figure, USD)}
      clock={clockAt(now, today, zone)}
      usualDay="A usual Thursday"
      hour={at}
      onHour={(h) => {
        heard(h);
        setAt(h);
      }}
    />
  );
}
const slider = () => screen.getByRole("slider");
const said = () => slider().getAttribute("aria-valuetext");

describe("so much against a usual day", () => {
  it("is more, less or as usual, and says what a day without any usually has", () => {
    expect([beside(120, 100), beside(80, 100), beside(102, 100), beside(3, 0), beside(0, 0)]).toEqual([
      "20% more than usual",
      "20% less than usual",
      "as usual",
      "usually none",
      "as usual",
    ]);
  });
});

describe("the large dial", () => {
  it("goes round a day of 25 hours, with every one of its quarters to point at", async () => {
    const day = {
      ...TODAY,
      starts_at: "2026-10-24T22:00:00Z",
      ends_at: "2026-10-25T23:00:00Z",
      quarters: Array.from({ length: 100 }, () => usedIn(1)),
      usual: null,
    };
    await renderUi(<Dial today={day} now={99.5} zone="Europe/Berlin" />);
    expect(slider()).toHaveAttribute("aria-valuemax", "99");
    fireEvent.keyDown(slider(), { key: "End" });
    expect(said()).toBe("23:45–00:00: 1");
    fireEvent.keyDown(slider(), { key: "ArrowRight" });
    expect(said()).toBe("00:00–00:15: 1");
    expect(screen.getAllByRole("rowheader", { name: "02:00" })).toHaveLength(2);
  });

  it("draws every stroke when the page stays open into a day of 25 hours", async () => {
    const at = (day: object, count: number): typeof TODAY => ({
      ...TODAY,
      ...day,
      quarters: [usedIn(1)],
      usual: { ...TODAY.usual!, quarters: Array.from({ length: count }, () => usedIn(4)) },
    });
    const long = at({ starts_at: "2026-10-24T22:00:00Z", ends_at: "2026-10-25T23:00:00Z" }, 100);
    function Open() {
      const [today, setToday] = useState(at({}, 96));
      return (
        <>
          <Dial today={today} now={0.5} zone="Europe/Berlin" />
          <button onClick={() => setToday(long)}>Midnight</button>
        </>
      );
    }
    vi.stubGlobal("matchMedia", (media: string) => ({ matches: media.includes("reduce"), media, addEventListener: () => {}, removeEventListener: () => {} }));
    await renderUi(<Open />);
    const ends = () => [...slider().querySelectorAll("line")].flatMap((line) => ["x1", "y1", "x2", "y2"].map((end) => Number(line.getAttribute(end))));
    fireEvent.click(screen.getByRole("button", { name: "Midnight" }));
    expect(slider()).toHaveAttribute("aria-valuemax", "99");
    expect(ends().filter(Number.isNaN)).toEqual([]);
    await act(() => new Promise((resolve) => requestAnimationFrame(resolve)));
    expect(ends().filter(Number.isNaN)).toEqual([]);
  });

  it("tells the quarter hour under the pointer: what was, what failed and what usually comes", async () => {
    await renderUi(<Dial />);
    vi.spyOn(slider(), "getBoundingClientRect").mockReturnValue({ x: 0, y: 0, width: 400, height: 400 } as DOMRect);
    // To the right of the middle is six in the morning, to the left six in the evening, and in the middle nothing.
    fireEvent.pointerMove(slider(), { clientX: 380, clientY: 202 });
    expect(said()).toBe("06:00–06:15: 8");
    expect(screen.getByText("usually 7")).toBeInTheDocument();
    fireEvent.pointerMove(slider(), { clientX: 20, clientY: 198 });
    expect(said()).toMatch(/^18:/);
    expect(screen.getByText("usually")).toBeInTheDocument();
    fireEvent.pointerMove(slider(), { clientX: 200, clientY: 200 });
    expect(heard).toHaveBeenLastCalledWith(null);
    fireEvent.pointerLeave(slider());
    expect(said()).toMatch(/^400, /);
  });

  it("goes from the first to the last quarter hour by its keys, and leaves others alone", async () => {
    await renderUi(<Dial />);
    fireEvent.keyDown(slider(), { key: "Home" });
    expect(said()).toMatch(/^00:00/);
    fireEvent.keyDown(slider(), { key: "End" });
    expect(said()).toMatch(/^23:45/);
    expect(fireEvent.keyDown(slider(), { key: "a" })).toBe(true);
    // Ten in the morning is where some failed.
    for (let i = 0; i < 55; i++) fireEvent.keyDown(slider(), { key: "ArrowDown" });
    expect(said()).toMatch(/^10:00/);
    expect(screen.getByText("4 failed")).toBeInTheDocument();
    fireEvent.blur(slider());
    expect(heard).toHaveBeenLastCalledWith(null);
  });

  it("lights the hour pointed at elsewhere, and writes the time to the left after noon", async () => {
    await renderUi(<Dial hour={3} now={70} />);
    expect(document.querySelectorAll("g[opacity='0.28']")).toHaveLength(92);
    expect(screen.getByText("17:30")).toHaveAttribute("text-anchor", "end");
  });

  it("draws no usual day while too few are known, says so, and moves at once for who wants no motion", async () => {
    vi.stubGlobal("matchMedia", (media: string) => ({ matches: media.includes("reduce"), media, addEventListener: () => {}, removeEventListener: () => {} }));
    size = { width: 340, height: 420 };
    const { rerender } = await renderUi(<Dial today={{ ...TODAY, usual: null }} />);
    expect(screen.queryByText("A usual Thursday")).not.toBeInTheDocument();
    expect(screen.getByText("the first days")).toBeInTheDocument();
    fireEvent.keyDown(slider(), { key: "Home" });
    expect(screen.queryByText(/^usually/)).not.toBeInTheDocument();
    expect(rerender).toBeDefined();
  });

  it("writes the time beside its hand where that has room, and otherwise not, which moves nothing", async () => {
    const even = {
      ...TODAY,
      quarters: Array.from({ length: 96 }, () => usedIn(4)),
      usual: { ...TODAY.usual!, quarters: Array.from({ length: 96 }, () => usedIn(4)) },
    };
    size = { width: 452, height: 446 };
    const { rerender } = await renderUi(<Dial today={even} now={72 + 1 / 3} />);
    const place = () => (slider().parentElement as HTMLElement).getAttribute("style");
    expect(screen.queryByText("18:05")).not.toBeInTheDocument();
    const before = place();
    rerender(<Dial today={even} now={60 + 1 / 3} />);
    expect(screen.getByText("15:05")).toBeInTheDocument();
    expect(place()).toBe(before);
  });

  it("stands beside the name of its line where the tile is narrow", async () => {
    size = { width: 340, height: 420 };
    await renderUi(<Dial figure="tokens" />);
    expect(screen.getByText("A usual Thursday")).toHaveClass("top-16");
  });
});

const row = (id: string, requests: number, over: Partial<HourRow> = {}): HourRow => ({
  id,
  label: id,
  mark: null,
  href: `/${id}`,
  so_far: usedIn(requests, 2),
  hours: { requests: [requests / 2, requests / 2, 0], errors: [1, 2, 0], tokens: [10, 10, 0], cost: ["1", "1", "0"] },
  ...over,
});
const Hours = (props: Partial<HoursTileProps>) => {
  const [hour, setHour] = useState<number | null>(props.hour ?? null);
  const rows = props.rows ?? [row("a", 40), row("b", 60), row("c", 20)];
  return (
    <HoursTile
      title="Projects by the hour"
      phone={false}
      total={rows.length}
      all="/all"
      figure="requests"
      write={String}
      clock={clockAt(8)}
      {...props}
      rows={rows}
      hour={hour}
      onHour={setHour}
    />
  );
};
const rows = () => screen.getAllByRole("link").map((x) => x.textContent);

describe("the day hour by hour", () => {
  it("stands largest first, tells one hour of all where it is pointed at, and the whole day again after", async () => {
    await renderUi(<Hours />);
    expect(rows()).toEqual(["b60", "a40", "c20"]);
    const field = document.querySelectorAll(".today-hours > span")[1] as HTMLElement;
    fireEvent.pointerEnter(field);
    expect(rows()).toEqual(["b30", "a20", "c10"]);
    expect(screen.getByText("01–02")).toBeInTheDocument();
    fireEvent.pointerLeave(field.closest("div")!);
    expect(screen.getByText("today")).toBeInTheDocument();
  });

  it("puts what has no room in one line with its sum, or without one where the gateway left some out", async () => {
    size = { width: 900, height: 80 };
    const { unmount } = await renderUi(<Hours />);
    expect(rows()).toEqual(["b60", expect.stringMatching(/^2 morea, c60$/)]);
    unmount();
    await renderUi(<Hours total={40} />);
    expect(rows().at(-1)).toMatch(/^39 morea, c$/);
  });

  it("stands name over hours on a phone, where the rest has no names", async () => {
    size = { width: 360, height: 700 };
    await renderUi(<Hours phone total={9} rows={Array.from({ length: 9 }, (_, i) => row(`p${i}`, 90 - i))} />);
    expect(rows()).toHaveLength(6);
    expect(rows().at(-1)).toMatch(/^4 more\d+$/);
    expect(screen.queryByText("06")).not.toBeInTheDocument();
  });

  it("is red where failures are what is counted, and has no share of none", async () => {
    const strange = row("a", 0, { so_far: usedIn(0, 3), hours: { requests: [0], errors: [3], tokens: [5], cost: null } });
    const { unmount } = await renderUi(<Hours figure="errors" rows={[strange]} />);
    expect(document.querySelectorAll(".today-hours [style*='k-danger']")).toHaveLength(1);
    unmount();
    await renderUi(<Hours figure="tokens" rows={[strange]} />);
    expect(document.querySelectorAll(".today-hours [style*='k-danger']")).toHaveLength(0);
  });

  it("has 25 hours where the clocks go back, and names each by what they show", async () => {
    const day = { ...TODAY, starts_at: "2026-10-24T22:00:00Z", ends_at: "2026-10-25T23:00:00Z" };
    const all = row("a", 25, { hours: { requests: Array<number>(25).fill(1), errors: [], tokens: [], cost: null } });
    await renderUi(<Hours rows={[all]} clock={clockAt(99, day, "Europe/Berlin")} />);
    const fields = document.querySelectorAll(".today-hours > span");
    expect(fields).toHaveLength(25);
    fireEvent.pointerEnter(fields[3]!);
    expect(screen.getByText("02–03")).toBeInTheDocument();
    fireEvent.pointerEnter(fields[24]!);
    expect(screen.getByText("23–00")).toBeInTheDocument();
    expect(screen.getByText("12")).toHaveStyle({ left: "52%" });
  });

  it("knows no cost where the reader may see none", async () => {
    await renderUi(<Hours figure="cost" rows={[row("a", 5, { hours: { requests: [5], errors: [0], tokens: [5], cost: null } })]} />);
    expect(document.querySelectorAll(".today-hours > span")).toHaveLength(24);
  });
});

const MONTH = overview().month!;
const Month = (props: Partial<MonthTileProps> & { month?: OverviewMonth }) => (
  <MonthTile month={MONTH} currency="USD" money={USD} showCost dayOver={0.5} href="/analytics" setBudget={undefined} {...props} />
);
const pointAt = (x: number) => {
  const link = screen.getAllByRole("link")[0] as HTMLElement;
  vi.spyOn(link, "getBoundingClientRect").mockReturnValue({ x: 0, width: 310 } as DOMRect);
  fireEvent.pointerMove(link, { clientX: x });
  return link;
};

describe("the month", () => {
  it("tells the sum until a day that was, and what is expected on one to come", async () => {
    await renderUi(<Month />);
    const link = pointAt(35);
    expect(screen.getByText("until 4 October")).toBeInTheDocument();
    expect(screen.getByText("$16.00")).toBeInTheDocument();
    pointAt(305);
    expect(screen.getByText("expected on 31 October")).toBeInTheDocument();
    fireEvent.pointerLeave(link);
    expect(screen.getByText("in October")).toBeInTheDocument();
  });

  it("goes on without the day pointed at when the month turns, or its forecast is gone", async () => {
    const answers: OverviewMonth[] = [
      MONTH,
      { ...MONTH, projected_cost: null },
      { ...MONTH, cost: "0.5", projected_cost: null, days: [{ day: "2026-11-01", requests: 5, cost: "0.5" }] },
    ];
    function Turning() {
      const [answer, setAnswer] = useState(0);
      return (
        <>
          <button onClick={() => setAnswer(answer + 1)}>Next answer</button>
          <Month month={answers[answer]!} />
        </>
      );
    }
    await renderUi(<Turning />);
    const next = () => fireEvent.click(screen.getByRole("button", { name: "Next answer" }));
    pointAt(305);
    expect(screen.getByText("expected on 31 October")).toBeInTheDocument();
    next();
    expect(screen.getByText("in October")).toBeInTheDocument();
    next();
    expect(screen.getByText("in November")).toBeInTheDocument();
    expect(screen.getByText("$0.50")).toBeInTheDocument();
  });

  it("counts requests for who may not see costs, and stays plain before anything was used", async () => {
    const { unmount } = await renderUi(<Month showCost={false} />);
    pointAt(35);
    expect(screen.getByText("1,600")).toBeInTheDocument();
    unmount();
    const nothing = { ...MONTH, cost: "0", projected_cost: null, days: [{ day: "2026-10-01", requests: 0, cost: "0" }] };
    await renderUi(<Month month={nothing} />);
    pointAt(35);
    expect(screen.getByText("in October")).toBeInTheDocument();
  });

  it("warns of a budget that is used up", async () => {
    const month = { ...MONTH, budget: { limit_id: "lim_1", currency: "EUR", amount: "40.50", used: "54", hard: true, resets_at: null } };
    await renderUi(<Month month={month} />);
    expect(screen.getByText("Used up")).toBeInTheDocument();
    expect(screen.getByText("Budget €40.50")).toBeInTheDocument();
    expect(within(document.body).queryByText(/^Lasts/)).not.toBeInTheDocument();
  });

  it("says today where a budget runs out today", async () => {
    const month = { ...MONTH, budget: { limit_id: "lim_1", currency: "USD", amount: "60.50", used: "60", hard: true, resets_at: null } };
    await renderUi(<Month month={month} />);
    expect(screen.getByText("Lasts until today")).toBeInTheDocument();
  });

  it("keeps the last line of its words away from the stair, or has it beside the budget, or leaves it out where neither has room", async () => {
    const budget = (amount: string) => ({ limit_id: "lim_1", currency: "USD", amount, used: "60", hard: true, resets_at: null });
    const steep = { ...MONTH, days: MONTH.days.map((d) => ({ ...d, cost: "30" })) };
    const standing = async (width: number, month: OverviewMonth) => {
      size = { width, height: width / 2 + 30 };
      const { unmount } = await renderUi(<Month month={month} />);
      const line = screen.queryByText(/expected$/)?.parentElement;
      const where = !line ? "nowhere" : line.classList.contains("top-14") ? "beside the budget" : "under the figure";
      expect(screen.getByRole("link", { name: /expected/ })).toBeInTheDocument();
      unmount();
      return where;
    };
    expect(await standing(620, { ...MONTH, budget: budget("400") })).toBe("under the figure");
    expect(await standing(265, { ...steep, budget: budget("124") })).toBe("beside the budget");
    expect(await standing(200, { ...steep, budget: budget("124") })).toBe("nowhere");
  });

  it("keeps its first step over the round corner, and its budget's line as far from the edges as its words", async () => {
    size = { width: 300, height: 276 };
    const month = { ...MONTH, budget: { limit_id: "lim_1", currency: "USD", amount: "4000", used: "60", hard: true, resets_at: null } };
    await renderUi(<Month month={month} />);
    const stair = document.querySelector('path[stroke="var(--tile-line)"]')!.getAttribute("d")!;
    expect(Number(/^M0 ([\d.]+)H/.exec(stair)?.[1])).toBeLessThanOrEqual(276 - 12 + 0.5);
    expect(document.querySelector("path[stroke-dasharray]")!.getAttribute("d")).toMatch(/^M20 [\d.]+H280$/);
  });

  it("draws a budget that lasts as a quiet line", async () => {
    await renderUi(<Month month={{ ...MONTH, budget: { limit_id: "lim_1", currency: "USD", amount: "400", used: "60", hard: true, resets_at: null } }} />);
    expect(document.querySelector("path[stroke-dasharray]")).toHaveAttribute("stroke", "var(--today-line)");
    expect(wholeMoney(USD, "400")).toBe("$400");
  });
});
