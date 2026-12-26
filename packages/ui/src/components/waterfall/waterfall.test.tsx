import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { setFormatTimeZone } from "../../format/index.js";
import { Waterfall, waterfallGuides, waterfallStep, type WaterfallRow } from "./waterfall.js";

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

  it("draws a span that took no time as a mark, and every bar on one axis", () => {
    const { container } = render(<Waterfall aria-label="By agent" rows={rows} />);
    const bars = [...container.querySelectorAll<HTMLElement>(".rounded-bar")];
    expect(bars.map((b) => parseFloat(b.style.left))).toEqual([0, expect.closeTo(3.333, 2), 15, 75]);
    expect(bars[3]).toHaveStyle({ width: "0%" });
    expect(bars[3]).toHaveClass("min-w-2");
  });

  it("draws a quiet row's bar faint, and the chosen one full whatever it is", () => {
    const quiet = [rows[0]!, { ...rows[1]!, quiet: true }];
    const { container, rerender } = render(<Waterfall aria-label="By prompt" rows={quiet} onOpen={() => {}} />);
    const bars = () => [...container.querySelectorAll<HTMLElement>(".rounded-bar")];
    expect(bars()[0]).toHaveClass("bg-fg-tertiary");
    expect(bars()[1]).toHaveClass("bg-fill-3");
    rerender(<Waterfall aria-label="By prompt" rows={quiet} selected="explore" onOpen={() => {}} />);
    expect(bars()[1]).toHaveClass("bg-fg");
    expect(bars()[0]).toHaveClass("bg-fill-3");
  });

  it("labels the axis from zero in steps people read at a glance", () => {
    const { container } = render(<Waterfall aria-label="By agent" rows={rows} />);
    const axis = container.querySelector("[aria-hidden].h-28");
    expect(axis).toHaveTextContent("0 s5 s10 s");
  });

  it("labels a clock axis with the time of day on whole steps", () => {
    const { container } = render(
      <Waterfall aria-label="By prompt" scale="clock" rows={[{ id: "a", label: "Prompt 1", start: T0 + 20 * 60_000, end: T0 + 3 * 3_600_000 }]} />,
    );
    const ticks = [...container.querySelectorAll("[aria-hidden].h-28 span span")].map((s) => s.textContent);
    expect(ticks.length).toBeGreaterThanOrEqual(2);
    expect(ticks.every((tick) => /^\d{2}:\d{2}$/.test(tick ?? ""))).toBe(true);
  });

  it("writes clock ticks in the time zone the app sets", () => {
    setFormatTimeZone("Asia/Tokyo");
    try {
      const { container } = render(
        <Waterfall aria-label="By prompt" scale="clock" rows={[{ id: "a", label: "Prompt 1", start: T0 + 20 * 60_000, end: T0 + 3 * 3_600_000 }]} />,
      );
      expect([...container.querySelectorAll("[aria-hidden].h-28 span span")].map((s) => s.textContent)).toEqual(["04:00", "05:00"]);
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
