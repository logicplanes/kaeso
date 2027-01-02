import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { setFormatTimeZone } from "../../format/index.js";
import { wallClock } from "@logicplanes/taso/parts";
import { clockTicks, Waterfall, waterfallGuides, waterfallStep, type WaterfallRow } from "./waterfall.js";

const axisOf = (container: HTMLElement) => [...container.querySelectorAll(".text-caption")].map((label) => label.textContent);
const barsOf = (container: HTMLElement) => [...container.querySelectorAll<HTMLElement>(".rounded-bar")];

const T0 = Date.UTC(2026, 11, 5, 17, 56, 0);
const rows: WaterfallRow[] = [
  { id: "main", label: "Main agent", detail: "11 requests", start: T0, end: T0 + 12_000, value: "$0.0062", share: 0.69 },
  {
    id: "explore",
    label: "Explore",
    badges: <span>Haiku</span>,
    detail: "5 requests",
    start: T0 + 400,
    end: T0 + 3100,
    value: "$0.0010",
    share: 0.11,
    depth: 1,
  },
  { id: "review", label: "general-purpose", detail: "3 requests", start: T0 + 1800, end: T0 + 2600, value: "$0.0018", share: 0.2, depth: 2 },
  { id: "plan", label: "Plan", detail: "1 request", start: T0 + 9000, end: T0 + 9000, value: "$0.0001", share: 0, depth: 1 },
];

describe("Waterfall", () => {
  it("reads every row as its name, detail, start and duration, share and value", () => {
    render(<Waterfall aria-label="By agent" rows={rows} />);
    const items = screen.getAllByRole("listitem");
    expect(items).toHaveLength(4);
    expect(items[1]).toHaveTextContent("Explore");
    expect(items[1]).toHaveTextContent("5 requests");
    expect(items[1]).toHaveTextContent("Started after 400 ms, took 2.7 s");
    expect(items[1]).toHaveTextContent("11%");
    expect(items[1]).toHaveTextContent("$0.0010");
    expect(screen.getByRole("group", { name: "By agent" })).toBeInTheDocument();
  });

  it("writes the durations beside the bars with one decimal, so they stand under each other", () => {
    const { container } = render(
      <Waterfall
        aria-label="By agent"
        rows={[
          { id: "a", label: "Explore", start: T0, end: T0 + 9000, value: "$0.01" },
          { id: "b", label: "Plan", start: T0, end: T0 + 9240, value: "$0.01" },
        ]}
      />,
    );
    const beside = [...container.querySelectorAll("li span[aria-hidden]")].map((el) => el.textContent).filter((text) => text?.endsWith(" s"));
    expect(beside).toEqual(["9.0 s", "9.2 s"]);
  });

  it("writes no tenths of a second where a row took minutes", () => {
    const { container } = render(
      <Waterfall
        aria-label="By agent"
        rows={[
          { id: "a", label: "Explore", start: T0, end: T0 + 39_000 },
          { id: "b", label: "Plan", start: T0, end: T0 + 742_000 },
        ]}
      />,
    );
    expect([...container.querySelectorAll("li span[aria-hidden].col-span-full")].map((el) => el.textContent)).toEqual(["39 s", "12 min 22 s"]);
  });

  it("never writes a little as nothing, nor nearly all as everything", () => {
    render(
      <Waterfall
        aria-label="By prompt"
        rows={[
          { id: "a", label: "Prompt 1", start: T0, end: T0 + 1000, share: 0.998 },
          { id: "b", label: "Prompt 2", start: T0, end: T0 + 1000, share: 0.002 },
          { id: "c", label: "Prompt 3", start: T0, end: T0 + 1000, share: 0 },
        ]}
      />,
    );
    const [most, little, none] = screen.getAllByRole("listitem");
    expect(most).toHaveTextContent(">99%");
    expect(little).toHaveTextContent("<1%");
    expect(none).toHaveTextContent("0%");
    expect(none).not.toHaveTextContent("<");
  });

  it("draws a span that took no time as a mark inside the axis, and every bar on one axis", () => {
    const { container } = render(<Waterfall aria-label="By agent" rows={rows} />);
    const bars = barsOf(container);
    expect(bars.map((b) => parseFloat(b.style.insetInlineStart.replace("min(", "")))).toEqual([0, expect.closeTo(3.333, 2), 15, 75]);
    expect(bars[3]).toHaveStyle({ width: "0%" });
    expect(bars[3]).toHaveClass("min-w-4");
  });

  it("draws work that came in pieces as a thin line, and red only what failed as a whole", () => {
    const { container } = render(<Waterfall aria-label="By prompt" rows={[rows[0]!, { ...rows[1]!, quiet: true }, { ...rows[2]!, failed: true }]} />);
    const [run, pieces, failed] = barsOf(container);
    expect(run).toHaveClass("h-8", "bg-viz-1");
    expect(pieces).toHaveClass("h-2", "bg-viz-1");
    expect(failed).toHaveClass("h-8", "bg-danger");
  });

  it("keeps the chosen bar's color and draws the others grey", () => {
    const { container } = render(<Waterfall aria-label="By agent" rows={rows} selected="explore" onOpen={() => {}} />);
    expect(barsOf(container).map((bar) => bar.classList.contains("bg-viz-1"))).toEqual([false, true, false, false]);
    expect(barsOf(container)[0]).toHaveClass("bg-fg-disabled");
  });

  it("labels the axis from zero in steps people read at a glance", () => {
    const { container } = render(<Waterfall aria-label="By agent" rows={rows} />);
    expect(axisOf(container)).toEqual(["0 s", "5 s", "10 s"]);
  });

  it.each([1, 3, 4, 5, 7])("ends the axis of a run of %i ms with the run", (ms) => {
    const { container } = render(<Waterfall aria-label="By agent" rows={[{ id: "a", label: "A", start: T0, end: T0 + ms }]} />);
    const places = [...container.querySelectorAll<HTMLElement>("span.absolute.inset-y-0")].map((tick) => tick.style.insetInlineStart);
    expect(new Set(places).size).toBe(places.length);
  });

  it("writes clock ticks in the time zone the app sets", () => {
    setFormatTimeZone("Asia/Tokyo");
    try {
      const { container } = render(
        <Waterfall aria-label="By prompt" scale="clock" rows={[{ id: "a", label: "Prompt 1", start: T0 + 20 * 60_000, end: T0 + 3 * 3_600_000 }]} />,
      );
      expect(axisOf(container)).toEqual(["04:00", "05:00"]);
    } finally {
      setFormatTimeZone(undefined);
    }
  });

  it("puts the hours on whole steps of the zone's own clock, and names the day where one begins", () => {
    setFormatTimeZone("Asia/Kolkata");
    try {
      const { container } = render(
        <Waterfall aria-label="By prompt" scale="clock" rows={[{ id: "a", label: "Prompt 1", start: T0, end: T0 + 9 * 3_600_000 }]} />,
      );
      expect(axisOf(container)).toEqual(["6 Dec", "03:00", "06:00"]);
    } finally {
      setFormatTimeZone(undefined);
    }
  });

  it("names days, not midnights, on an axis of several days", () => {
    setFormatTimeZone("Europe/Berlin");
    try {
      const { container } = render(
        <Waterfall aria-label="By prompt" scale="clock" rows={[{ id: "a", label: "Prompt 1", start: T0, end: T0 + 3 * 86_400_000 }]} />,
      );
      expect(axisOf(container)).toEqual(["6 Dec", "7 Dec", "8 Dec"]);
    } finally {
      setFormatTimeZone(undefined);
    }
  });

  it("makes each row a toggle that names the chosen one pressed", async () => {
    const onOpen = vi.fn();
    render(<Waterfall aria-label="By agent" rows={rows} selected="explore" onOpen={onOpen} />);
    const toggles = screen.getAllByRole("button");
    expect(toggles[1]).toHaveAttribute("aria-pressed", "true");
    expect(toggles[0]).toHaveAttribute("aria-pressed", "false");
    await userEvent.click(toggles[2]!);
    expect(onOpen).toHaveBeenCalledWith("review");
  });

  it("leaves a row plain that opens nothing, among rows that do", () => {
    render(<Waterfall aria-label="By agent" rows={[{ ...rows[0]!, opens: false }, rows[1]!]} onOpen={() => {}} />);
    expect(screen.getAllByRole("button")).toHaveLength(1);
    expect(screen.getByRole("button")).toHaveTextContent("Explore");
    expect(screen.getAllByRole("listitem")).toHaveLength(2);
  });

  it("says every toggle is not pressed while none is chosen", () => {
    render(<Waterfall aria-label="By agent" rows={rows} onOpen={() => {}} />);
    expect(screen.getAllByRole("button").map((b) => b.getAttribute("aria-pressed"))).toEqual(["false", "false", "false", "false"]);
  });

  it("leaves rows plain when nothing opens them", () => {
    render(<Waterfall aria-label="By agent" rows={rows} />);
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("shows skeleton rows while loading and its sentence when empty", () => {
    const { rerender } = render(<Waterfall aria-label="By prompt" rows={[]} loading loadingRows={2} />);
    expect(screen.getByRole("group", { name: "By prompt" })).toHaveAttribute("aria-busy", "true");
    rerender(<Waterfall aria-label="By prompt" rows={[]} empty="No requests of this session in this range" />);
    expect(screen.getByRole("group", { name: "By prompt" })).toHaveTextContent("No requests of this session in this range");
  });

  it("forces a state on the first row for state matrices", () => {
    render(<Waterfall aria-label="By agent" rows={rows} onOpen={() => {}} data-force="hover" />);
    expect(screen.getAllByRole("button")[0]).toHaveAttribute("data-force", "hover");
    expect(screen.getAllByRole("button")[1]).not.toHaveAttribute("data-force");
  });
});

describe("waterfallGuides", () => {
  it("continues a guide only while a sibling at its depth still follows", () => {
    expect(waterfallGuides([0, 1, 2, 1, 0])).toEqual([[], [true], [true, false], [false], []]);
    expect(waterfallGuides([0, 1, 1, 2])).toEqual([[], [true], [false], [false, false]]);
  });
});

describe("waterfallStep", () => {
  it("splits a span into at most four whole steps", () => {
    expect(waterfallStep(12_000)).toBe(5000);
    expect(waterfallStep(800)).toBe(200);
    expect(waterfallStep(3 * 3_600_000)).toBe(3_600_000);
    expect(waterfallStep(30 * 24 * 3_600_000)).toBe(8 * 24 * 3_600_000);
  });
});

describe("clockTicks", () => {
  it("has both of the hours an autumn night has twice", () => {
    const ticks = clockTicks(Date.parse("2026-10-25T00:30:00Z"), Date.parse("2026-10-25T01:30:00Z"), 900_000, wallClock("Europe/Berlin"));
    expect(ticks.map(({ at }) => new Date(at).toISOString().slice(11, 16))).toEqual(["00:30", "00:45", "01:00", "01:15", "01:30"]);
  });

  it("begins a short axis on a whole step of a clock half an hour off", () => {
    const ticks = clockTicks(Date.parse("2026-12-05T18:22:00Z"), Date.parse("2026-12-05T18:58:00Z"), 600_000, wallClock("Asia/Kolkata"));
    expect(ticks.map(({ at, midnight }) => [new Date(at).toISOString().slice(11, 16), midnight])).toEqual([
      ["18:30", true],
      ["18:40", false],
      ["18:50", false],
    ]);
  });

  it("leaves out an hour the clock skips and keeps the others whole", () => {
    const ticks = clockTicks(Date.parse("2026-03-28T23:00:00Z"), Date.parse("2026-03-29T03:00:00Z"), 3_600_000, wallClock("Europe/Berlin"));
    expect(ticks.map(({ at, midnight }) => [new Date(at).toISOString().slice(11, 16), midnight])).toEqual([
      ["23:00", true],
      ["00:00", false],
      ["01:00", false],
      ["02:00", false],
      ["03:00", false],
    ]);
  });
});
