import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { BarChart } from "./bar.js";
import { TimeseriesChart } from "./timeseries.js";
import { Donut } from "./donut.js";
import { Sparkline } from "./sparkline.js";
import { Sankey } from "./sankey.js";
import { Heatmap } from "./heatmap.js";
import { Legend, Swatch, assignSeries } from "./core.js";
import { valueAxis } from "./domain.js";
import { toPlot } from "../../../test/to-plot.js";

let width = 640;
beforeEach(() => {
  width = 640;
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockImplementation(() => width);
});
afterEach(() => vi.restoreAllMocks());

const texts = (el: Element) => [...el.querySelectorAll("text")].map((t) => t.textContent);
const day = (d: number) => new Date(Date.UTC(2026, 9, d)).toISOString();
const live = () => document.querySelector("[aria-live=polite]")?.textContent ?? "";

describe("the shared rule for edge cases", () => {
  it("ends an axis on its outermost lines, over the highest value and under the lowest", () => {
    const axis = (values: number[], length = 200) => valueAxis(values, (v) => String(v), length).ticks;
    expect(axis([1800, 4187])).toEqual([0, 2500, 5000]);
    expect(axis([12, 138])).toEqual([0, 50, 100, 150]);
    expect(axis([2.1, 4.82])).toEqual([0, 2.5, 5]);
    expect(axis([15.2])).toEqual([0, 5, 10, 15, 20]);
    expect(axis([0.5, 1])).toEqual([0, 0.5, 1]);
    expect(axis([-3, -1])).toEqual([-3, -2, -1, 0]);
    expect(axis([0, 0])).toEqual([0]);
    expect(axis([])).toEqual([0]);
    for (let i = 1; i < 4000; i += 7) {
      const max = i ** 1.7 / 9;
      const { lo, hi, ticks } = valueAxis([max, -max / (1 + (i % 9))], (v) => String(v), 200);
      expect(ticks[0]).toBe(lo);
      expect(ticks.at(-1)).toBe(hi);
      expect(hi).toBeGreaterThanOrEqual(max * (1 - 1e-9));
      expect(lo).toBeLessThanOrEqual((-max / (1 + (i % 9))) * (1 - 1e-9));
      expect(ticks.length).toBeLessThanOrEqual(9);
    }
  });

  it("counts whole things in whole steps, never writes one value twice, and has fewer lines where it is low", () => {
    expect(valueAxis([1, 0], String).ticks).toEqual([0, 1]);
    expect(valueAxis([3, 1], String).ticks).toEqual([0, 1, 2, 3]);
    expect(valueAxis([0.004], (v) => v.toFixed(2)).ticks).toEqual([0, 0.005]);
    expect(valueAxis([0.001], () => "$0").ticks).toEqual([0]);
    expect(valueAxis([138], String, 48).ticks).toEqual([0, 150]);
    expect(valueAxis([513], String, 60).ticks).toEqual([0, 300, 600]);
    expect(valueAxis([175], String, 60).ticks).toEqual([0, 100, 200]);
    expect(valueAxis([138], String, 20).ticks.length).toBe(2);
  });

  it("gives a lone series series 1", () => {
    expect([...assignSeries(["input"]).values()]).toEqual([0]);
  });
});

describe("BarChart edge cases", () => {
  const week = ["Mon", "Tue", "Wed"];

  it("grows a negative bar down from the zero line, a step stronger than the grid", () => {
    const { container } = render(<BarChart aria-label="Change" categories={week} series={[{ id: "c", label: "Change", values: [4, -3, 2] }]} />);
    const baseline = [...container.querySelectorAll("line")].find((l) => l.getAttribute("stroke") === "var(--k-line)")!;
    const zero = Number(baseline.getAttribute("y1")) - 0.5;
    const bars = [...container.querySelectorAll("[role=group] path")].map((p) => p.getAttribute("d")!);
    const ends = bars.map((d) => [...d.matchAll(/V([\d.]+)/g)].map((m) => Number(m[1])));
    expect(Math.min(...ends[0]!)).toBeLessThan(zero);
    expect(Math.max(...ends[1]!)).toBeGreaterThan(zero);
    expect(texts(container)).toContain("-4");
  });

  it("treats zeros as data with a single 0 on the axis, and nothing at all as empty", () => {
    const { container, rerender } = render(<BarChart aria-label="Requests" categories={week} series={[{ id: "r", label: "Requests", values: [0, 0, 0] }]} />);
    expect(screen.queryByText("No data for this period")).toBeNull();
    expect(texts(container).filter((t) => /^\d/.test(t ?? ""))).toEqual(["0"]);
    rerender(<BarChart aria-label="Requests" categories={[]} series={[]} />);
    expect(screen.getByText("No data for this period")).toBeInTheDocument();
  });

  it("writes huge values on the axis in short form and makes room for the widest label", () => {
    const { container } = render(<BarChart aria-label="Tokens" categories={week} series={[{ id: "t", label: "Tokens", values: [1e12, 2e12, 3e12] }]} />);
    expect(texts(container)).toContain("3T");
    expect(screen.getByRole("table", { hidden: true })).toHaveTextContent("3,000,000,000,000");
  });

  it("ends a long category name in an ellipsis inside its margin, keeping the full name", () => {
    width = 320;
    const name = "checkout-web-production-eu-west-1";
    const { container } = render(
      <BarChart aria-label="Spend" layout="horizontal" categories={[name, "staging"]} series={[{ id: "s", label: "Spend", values: [12, 3] }]} />,
    );
    const label = [...container.querySelectorAll("text")].find((t) => t.textContent.endsWith("…"))!;
    expect(name.startsWith(label.textContent.slice(0, -1))).toBe(true);
    expect(Number(label.getAttribute("x"))).toBe(-12);
  });

  it("sets two series across side by side within the row, each with its own value", () => {
    const { container } = render(
      <BarChart
        aria-label="Tokens by key"
        layout="horizontal"
        categories={["a", "b"]}
        series={[
          { id: "i", label: "Input", values: [10, 20] },
          { id: "o", label: "Output", values: [5, 8] },
        ]}
      />,
    );
    const ys = [...container.querySelectorAll("[role=group] path")].map((p) => Number(/^M[\d.]+ ([\d.]+)/.exec(p.getAttribute("d")!)?.[1]));
    expect(new Set(ys).size).toBe(4);
    expect(texts(container)).toEqual(expect.arrayContaining(["10", "5", "20", "8"]));
  });

  it("writes a missing value as a dash in its label, tooltip, live line and table, and leaves it out of the shares", async () => {
    const series = [
      { id: "i", label: "Input", values: [4, Number.NaN] },
      { id: "o", label: "Output", values: [2, 6] },
    ];
    const { container } = render(<BarChart aria-label="Tokens" layout="horizontal" categories={["web", "worker"]} series={series} highlight={1} />);
    expect(texts(container)).toEqual(expect.arrayContaining(["4", "2", "–", "6"]));
    const tip = container.querySelector("div[role=presentation]")!;
    expect(tip).toHaveTextContent(/^worker\s*Input\s*–\s*Output\s*6\s*100%$/);
    await toPlot();
    await userEvent.keyboard("{End}");
    expect(live()).toBe("worker: Input –, Output 6");
    expect(screen.getByRole("table", { hidden: true })).toHaveTextContent("worker–6");
    expect(container).not.toHaveTextContent("NaN");
  });

  it("totals only the values it has when it stacks", async () => {
    render(
      <BarChart
        aria-label="Tokens"
        layout="stacked"
        categories={week}
        series={[
          { id: "i", label: "Input", values: [1, Number.NaN, 3] },
          { id: "o", label: "Output", values: [3, 2, Number.POSITIVE_INFINITY] },
        ]}
        highlight={1}
      />,
    );
    const tip = document.querySelector("div[role=presentation]")!;
    expect(tip).toHaveTextContent(/^Tue\s*2\s*Input\s*–\s*Output\s*2\s*100%$/);
    await toPlot();
    await userEvent.keyboard("{End}");
    expect(live()).toBe("Wed: Input 3, Output –, Total 3");
    expect(screen.getByRole("table", { hidden: true })).not.toHaveTextContent(/NaN|∞/);
  });

  it("toggles series from the legend, and says so when every series is hidden", async () => {
    render(
      <BarChart
        aria-label="Tokens"
        categories={week}
        series={[
          { id: "i", label: "Input", values: [1, 2, 3] },
          { id: "o", label: "Output", values: [3, 2, 1] },
        ]}
      />,
    );
    const legend = screen.getByRole("list", { name: "Legend" });
    await userEvent.click(within(legend).getByRole("button", { name: "Input" }));
    expect(within(legend).getByRole("button", { name: "Input" })).toHaveAttribute("aria-pressed", "false");
    await userEvent.click(within(legend).getByRole("button", { name: "Output" }));
    expect(screen.getByText("Every series is hidden. Choose one in the legend to show it.")).toBeInTheDocument();
    expect(legend).toBeInTheDocument();
  });

  it("shows the table at the chart's height, with one label and no pressed state on the toggle", async () => {
    render(<BarChart aria-label="Tokens" categories={week} series={[{ id: "t", label: "Tokens", values: [1, 2, 3] }]} />);
    const toggle = screen.getByRole("button", { name: "View as table" });
    expect(toggle).not.toHaveAttribute("aria-pressed");
    await userEvent.click(toggle);
    expect(screen.getByRole("button", { name: "View as chart" })).toBeInTheDocument();
    const region = screen.getByRole("region", { name: "Tokens, table" });
    expect(region.closest("figure > div")).toHaveStyle({ height: "240px" });
    expect(within(region).getAllByRole("columnheader")[1]).toHaveClass("text-right", "sticky");
  });
});

describe("TimeseriesChart edge cases", () => {
  it("labels each of seven days once", () => {
    width = 900;
    const points = Array.from({ length: 7 }, (_, i) => ({ t: day(6 + i), v: i + 1 }));
    const { container } = render(<TimeseriesChart aria-label="Spend" timeZone="UTC" series={[{ id: "s", label: "Spend", points }]} />);
    const days = texts(container).filter((t) => /Oct/.test(t ?? ""));
    expect(days.length).toBeGreaterThan(2);
    expect(new Set(days).size).toBe(days.length);
  });

  it("draws a lone point as a dot under the day, and a negative value inside the plot", () => {
    const { container, rerender } = render(
      <TimeseriesChart aria-label="Requests" timeZone="UTC" series={[{ id: "r", label: "Requests", points: [{ t: day(12), v: 4812 }] }]} />,
    );
    expect(container.querySelectorAll("circle[data-point]")).toHaveLength(1);
    expect(texts(container)).toContain("12 Oct");
    rerender(
      <TimeseriesChart aria-label="Change" timeZone="UTC" series={[{ id: "c", label: "Change", points: [4, -6, 2].map((v, i) => ({ t: day(6 + i), v })) }]} />,
    );
    expect(texts(container)).toEqual(expect.arrayContaining(["0", "-6"]));
  });

  it("keeps the dashed partial line and a dot for a point between gaps", () => {
    const { container } = render(
      <TimeseriesChart
        aria-label="Errors"
        timeZone="UTC"
        series={[{ id: "e", label: "Errors", points: [1, Number.NaN, 3, Number.NaN, 2].map((v, i) => ({ t: day(6 + i), v })) }]}
      />,
    );
    expect(container.querySelectorAll("circle[data-point]")).toHaveLength(3);
    expect(screen.getByRole("table", { hidden: true })).toHaveTextContent("–");
  });
});

describe("Donut edge cases", () => {
  it("fills its width, groups past the eighth slice and hides the center when empty", () => {
    const slices = Array.from({ length: 11 }, (_, i) => ({ id: `m${i}`, label: `model-${i}`, value: 20 - i }));
    const { container, rerender } = render(<Donut aria-label="Spend" slices={slices} />);
    expect(container.firstElementChild).toHaveClass("w-full");
    const legend = screen.getByRole("list", { name: "Legend" });
    expect(within(legend).getAllByRole("listitem")).toHaveLength(8);
    expect(legend).toHaveTextContent("Other");
    rerender(<Donut aria-label="Spend" slices={slices.map((s) => ({ ...s, value: 0 }))} />);
    expect(screen.getByText("No data for this period")).toBeInTheDocument();
    expect(screen.queryByText("Total")).toBeNull();
  });
});

describe("Sparkline edge cases", () => {
  it("draws a quiet line with no values, a dot at the newest end for one, and centres a flat series", () => {
    const { container, rerender } = render(<Sparkline aria-label="Requests" values={[]} />);
    expect(container.querySelector("line")).toHaveAttribute("stroke", "var(--k-line-strong)");
    expect(container.querySelectorAll("circle")).toHaveLength(0);
    rerender(<Sparkline aria-label="Requests" values={[5]} />);
    expect(container.querySelector("[data-dot] path")?.getAttribute("d")).toBe("M76 12h0");
    rerender(<Sparkline aria-label="Requests" values={[5, 5, 5]} />);
    expect(container.querySelector("[data-dot] path")?.getAttribute("d")).toBe("M76 12h0");
  });
});

describe("Sankey edge cases", () => {
  const nodes = [
    { id: "web", label: "checkout-web" },
    { id: "gpt", label: "gpt-5" },
    { id: "openai", label: "OpenAI" },
  ];
  const links = [
    { source: "web", target: "gpt", value: 4200 },
    { source: "gpt", target: "openai", value: 4200 },
  ];

  it("is empty without flows, and walks its nodes from the keyboard", async () => {
    const { rerender } = render(<Sankey aria-label="Routes" nodes={nodes} links={[]} />);
    expect(screen.getByText("No data for this period")).toBeInTheDocument();
    rerender(<Sankey aria-label="Routes" nodes={nodes} links={links} />);
    await toPlot();
    expect(live()).toBe("checkout-web: 4,200");
    await userEvent.keyboard("{ArrowRight}");
    expect(live()).toBe("gpt-5: 4,200");
  });

  it("drops the values before it shortens names when narrow, keeping the full name", () => {
    width = 260;
    const { container } = render(<Sankey aria-label="Routes" nodes={nodes} links={links} />);
    expect(container.querySelectorAll("tspan")).toHaveLength(0);
    expect(container.querySelector("text title")).toHaveTextContent(/4,200$/);
  });
});

describe("legend and swatch", () => {
  it("draws an off swatch as an outline in its color, keeps data colors in forced colors, and edges a soft tint", () => {
    const { container } = render(
      <>
        <Swatch color="var(--k-viz-2)" off />
        <Swatch color="var(--k-viz-1-soft)" />
      </>,
    );
    const [off, soft] = [...container.querySelectorAll<HTMLElement>("span")];
    expect(off).toHaveClass("data-mark");
    expect(off?.style.boxShadow).toBe("inset 0 0 0 1px var(--k-viz-2)");
    expect(off?.style.background).toBe("");
    expect(soft?.style.boxShadow).toBe("inset 0 0 0 1px var(--k-viz-1)");
  });

  it("is plain text without onToggle, so it never looks like a control", () => {
    render(<Legend items={[{ id: "a", label: "OpenAI", color: "var(--k-viz-1)" }]} />);
    const item = screen.getByText("OpenAI");
    expect(item).not.toHaveClass("rounded-pill");
    expect(screen.queryByRole("button")).toBeNull();
  });
});

describe("tooltip", () => {
  it("stays inside the chart at its bottom edge", () => {
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(80);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(160);
    const { container } = render(
      <BarChart aria-label="Tokens" height={120} categories={["a"]} series={[{ id: "t", label: "Tokens", values: [3] }]} highlight={0} />,
    );
    const tip = container.querySelector<HTMLElement>("div[role=presentation]")!;
    act(() => void fireEvent.pointerMove(container.querySelector("rect[fill=transparent]")!, { clientY: 118 }));
    expect(Number.parseFloat(tip.style.top)).toBeLessThanOrEqual(120);
  });
});

describe("BarChart, what one reads off it", () => {
  const hours = ["10:00", "11:00", "12:00"];
  const counts = [
    { id: "ok", label: "Succeeded", values: [40, 0, 12] },
    { id: "failed", label: "Failed", values: [2, 0, 1] },
  ];
  const plate = (container: HTMLElement) => [...container.querySelectorAll("rect[aria-hidden]")].map((r) => r.getAttribute("opacity"));
  const tip = (container: HTMLElement) => container.querySelector<HTMLElement>("div[role=presentation]");

  it("marks the place pointed at even where nothing was counted, and leaves every bar its color", () => {
    const { container } = render(<BarChart aria-label="Requests" layout="stacked" categories={hours} series={counts} />);
    fireEvent.pointerMove(container.querySelectorAll("rect[fill=transparent]")[1]!, { clientY: 40 });
    expect(plate(container)).toEqual(["0", "1", "0"]);
    expect([...container.querySelectorAll("[role=group] path")].every((p) => p.getAttribute("opacity") === "1")).toBe(true);
    expect(tip(container)).toHaveTextContent("11:00");
  });

  it("heads a stack's tooltip with what it adds up to, unless its parts aren't one whole", async () => {
    const chart = (shares: boolean) => <BarChart aria-label="Requests" layout="stacked" categories={hours} series={counts} shares={shares} highlight={0} />;
    const { container, rerender } = render(chart(true));
    expect(tip(container)).toHaveTextContent(/^10:00\s*42\s*Succeeded\s*40\s*95%\s*Failed\s*2\s*5%$/);
    await toPlot();
    await userEvent.keyboard("{Home}");
    expect(live()).toBe("10:00: Succeeded 40, Failed 2, Total 42");
    rerender(chart(false));
    expect(tip(container)).toHaveTextContent(/^10:00\s*Succeeded\s*40\s*Failed\s*2$/);
    expect(live()).toBe("10:00: Succeeded 40, Failed 2");
  });

  it("never says that a failure among many is nothing", () => {
    const { container } = render(
      <BarChart
        aria-label="Requests"
        layout="stacked"
        categories={["10:00"]}
        series={[
          { id: "ok", label: "Succeeded", values: [383] },
          { id: "failed", label: "Failed", values: [1] },
        ]}
        highlight={0}
      />,
    );
    expect(tip(container)).toHaveTextContent(/^10:00\s*384\s*Succeeded\s*383\s*>99%\s*Failed\s*1\s*<1%$/);
  });

  it("draws one outline around a stack still counting and names it once in the legend", () => {
    const { container, rerender } = render(
      <BarChart aria-label="Requests" layout="stacked" categories={hours} series={counts} partial={{ last: true, ongoing: true }} />,
    );
    const legend = screen.getByRole("list", { name: "Legend" });
    expect(container.querySelectorAll("path[data-outline]")).toHaveLength(1);
    expect(legend).toHaveTextContent("Still counting");
    expect(within(legend).getAllByRole("button")).toHaveLength(2);
    rerender(<BarChart aria-label="Requests" layout="stacked" categories={hours} series={counts} partial={{ first: true }} />);
    expect(legend).toHaveTextContent("Not a whole period");
    rerender(<BarChart aria-label="Requests" layout="stacked" categories={hours} series={counts} />);
    expect(container.querySelector("path[data-outline]")).toBeNull();
    expect(legend).not.toHaveTextContent(/counting|period/);
  });

  it("says nothing twice: a row with its whole name and its value has no tooltip, a cut name has", () => {
    width = 320;
    const long = "checkout-web-production-eu-west-1";
    const chart = (highlight: number) => (
      <BarChart
        aria-label="Spend"
        layout="horizontal"
        categories={[long, "staging"]}
        series={[{ id: "s", label: "Spend", values: [12, 3] }]}
        highlight={highlight}
      />
    );
    const { container, rerender } = render(chart(1));
    expect(plate(container)).toEqual(["0", "1"]);
    expect(tip(container)).toBeNull();
    rerender(chart(0));
    expect(tip(container)).toHaveTextContent(long);
  });

  it("brings out the one bar it is about, in the tooltip too", () => {
    const chart = (highlight: number) => (
      <BarChart
        aria-label="Requests"
        categories={hours}
        series={[{ id: "r", label: "Requests", color: "var(--k-viz-1)", values: [3, 5, 4] }]}
        emphasized={2}
        highlight={highlight}
      />
    );
    const { container, rerender } = render(chart(0));
    const grey = "var(--k-text-disabled)";
    expect([...container.querySelectorAll("[role=group] path")].map((p) => p.getAttribute("fill"))).toEqual([grey, grey, "var(--k-viz-1)"]);
    expect(tip(container)!.innerHTML).toContain(grey);
    rerender(chart(2));
    expect(tip(container)!.innerHTML).toContain("var(--k-viz-1)");
  });

  it("keeps two categories of one name apart", () => {
    const { container } = render(<BarChart aria-label="Requests" categories={["02:00", "02:00"]} series={[{ id: "r", label: "Requests", values: [3, 5] }]} />);
    const starts = [...container.querySelectorAll("[role=group] path")].map((p) => /^M([\d.]+)/.exec(p.getAttribute("d")!)![1]);
    expect(new Set(starts).size).toBe(2);
  });

  it("never lets the bars of many categories run into each other", () => {
    width = 320;
    const many = Array.from({ length: 90 }, (_, i) => `Day ${i + 1}`);
    const { container } = render(<BarChart aria-label="Requests" categories={many} series={[{ id: "r", label: "Requests", values: many.map(() => 5) }]} />);
    const spans = [...container.querySelectorAll("[role=group] path")].map((p) => {
      const xs = [...p.getAttribute("d")!.matchAll(/[MHQ]([\d.]+)/g)].map((m) => Number(m[1]));
      return [Math.min(...xs), Math.max(...xs)] as const;
    });
    expect(spans).toHaveLength(90);
    for (let i = 1; i < spans.length; i++) expect(spans[i]![0]).toBeGreaterThanOrEqual(spans[i - 1]![1]);
  });

  it("offers no table before there is anything in it", () => {
    const { rerender } = render(<BarChart aria-label="Requests" categories={[]} series={[]} loading />);
    expect(screen.getByRole("button", { name: "View as table" })).toBeDisabled();
    rerender(<BarChart aria-label="Requests" categories={hours} series={counts} loading />);
    expect(screen.getByRole("button", { name: "View as table" })).toBeEnabled();
  });

  it("stands the tooltip of a low chart over the plot, so the bars beside stay in sight", () => {
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(84);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockReturnValue(160);
    const plotHeight = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(96);
    // The test's browser has no offsetParent of its own.
    Object.defineProperty(HTMLElement.prototype, "offsetParent", {
      configurable: true,
      get(this: HTMLElement) {
        return this.parentElement;
      },
    });
    const top = () => {
      const { container, unmount } = render(<BarChart aria-label="Requests" categories={hours} series={counts} highlight={0} />);
      const at = Number.parseFloat(tip(container)!.style.top);
      unmount();
      return at;
    };
    expect(top()).toBe(-68);
    plotHeight.mockReturnValue(160);
    expect(top()).toBe(-68);
    plotHeight.mockReturnValue(200);
    expect(top()).toBeGreaterThanOrEqual(0);
    Reflect.deleteProperty(HTMLElement.prototype, "offsetParent");
  });
});

describe("BarChart stacks across zero", () => {
  const days = ["Mon", "Tue", "Wed"];
  const series = [
    { id: "credit", label: "Credit", values: [5, -2, 3] },
    { id: "debit", label: "Debit", values: [-4, -1, 2] },
    { id: "fee", label: "Fee", values: [0.01, 0, 1] },
  ];

  it("stacks positives up and negatives down, rounding only the outer segment, with tiny segments kept visible", async () => {
    const { container } = render(<BarChart aria-label="Balance" layout="stacked" categories={days} series={series} partial={{ first: true }} />);
    const paths = [...container.querySelectorAll("[role=group] path")];
    expect(paths.length).toBeGreaterThanOrEqual(7);
    const heights = paths.map((p) => [...p.getAttribute("d")!.matchAll(/[MV]([\d.]+)/g)].map((m) => Number(m[1])));
    expect(heights.every((h) => h.length > 0)).toBe(true);
    expect(container.querySelectorAll("path[data-partial]").length).toBeGreaterThan(0);
    await toPlot();
    await userEvent.keyboard("{Home}");
    expect(live()).toMatch(/^Mon, partial: Credit 5, Debit -4, Fee 0\.01/);
  });

  it("stacks across in a ranking, writes the total at the end, and puts a negative total on the left", async () => {
    const { container } = render(
      <BarChart
        aria-label="Net by key"
        layout="horizontal"
        categories={["web", "worker"]}
        series={[
          { id: "a", label: "A", values: [6, -5] },
          { id: "b", label: "B", values: [2, -3] },
        ]}
        highlight={1}
      />,
    );
    const values = [...container.querySelectorAll("text")];
    const negative = values.find((t) => t.textContent === "-5")!;
    expect(negative).toHaveAttribute("text-anchor", "end");
    expect(container.querySelector("div[role=presentation]")).toHaveTextContent("worker");
    await toPlot();
    await userEvent.keyboard("{ArrowDown}");
    expect(live()).toMatch(/^worker/);
  });

  it("follows the pointer across categories and lets go when it leaves", () => {
    const { container } = render(<BarChart aria-label="Tokens" categories={days} series={series.slice(0, 2)} />);
    const hit = [...container.querySelectorAll("rect[fill=transparent]")];
    fireEvent.pointerMove(hit[1]!, { clientY: 40 });
    expect(container.querySelector("div[role=presentation]")).toHaveTextContent("Tue");
    fireEvent.pointerLeave(hit[1]!);
    expect(container.querySelector("div[role=presentation]")).toBeNull();
  });

  it("stays quiet while it fails, with no tooltip and nothing to step through", async () => {
    render(<BarChart aria-label="Tokens" categories={days} series={series} error highlight={1} />);
    expect(screen.queryByRole("group", { name: "Tokens" })).toBeNull();
    expect(screen.queryByRole("list", { name: "Legend" })).toBeNull();
  });
});

describe("Heatmap from the pointer and keys", () => {
  it("walks every direction, clamps at the edges and lets go on blur", async () => {
    render(
      <>
        <Heatmap
          aria-label="Requests"
          rows={["Mon", "Tue"]}
          columns={["00", "01"]}
          values={[
            [1, 2],
            [3, 4],
          ]}
        />
        <button type="button">After</button>
      </>,
    );
    await toPlot();
    await userEvent.keyboard("{ArrowLeft}{ArrowUp}");
    expect(live()).toBe("Mon 00: 1");
    await userEvent.keyboard("{ArrowDown}{ArrowDown}{End}{ArrowRight}");
    expect(live()).toBe("Tue 01: 4");
    await userEvent.keyboard("{Home}");
    expect(live()).toBe("Tue 00: 3");
    await userEvent.keyboard("x");
    expect(live()).toBe("Tue 00: 3");
    await userEvent.tab();
    expect(live()).toBe("");
  });

  it("clears the pointer's cell when the pointer leaves or the grid scrolls", () => {
    const { container } = render(<Heatmap aria-label="Requests" rows={["Mon"]} columns={["00", "01"]} values={[[1, Number.NaN]]} />);
    fireEvent.pointerEnter(container.querySelector('[data-cell="0-1"]')!);
    expect(container.querySelector("div[role=presentation]")).toHaveTextContent("Mon 01");
    fireEvent.scroll(screen.getByRole("group", { name: "Requests" }));
    expect(container.querySelector("div[role=presentation]")).toBeNull();
    fireEvent.pointerEnter(container.querySelector('[data-cell="0-0"]')!);
    fireEvent.pointerLeave(container.querySelector("[data-heatmap-grid]")!);
    expect(container.querySelector("div[role=presentation]")).toBeNull();
  });
});

describe("TimeseriesChart kinds across zero", () => {
  const points = (vs: number[]) => vs.map((v, i) => ({ t: day(6 + i), v }));
  it("stacks negatives below the zero line and fills an area down to zero", () => {
    const series = [
      { id: "a", label: "A", points: points([3, -2, 4]) },
      { id: "b", label: "B", points: points([-1, -3, 2]) },
    ];
    const { container, rerender } = render(<TimeseriesChart aria-label="Net" timeZone="UTC" kind="stacked" series={series} highlight={1} />);
    expect(container.querySelectorAll(".chart-stack-fill")).toHaveLength(2);
    expect(container.querySelector("div[role=presentation]")).toHaveTextContent("A-2");
    rerender(<TimeseriesChart aria-label="Net" timeZone="UTC" kind="area" series={series.slice(0, 1)} hideLegend threshold={{ value: 5, label: "Limit" }} />);
    expect(screen.getByText("Limit")).toBeInTheDocument();
    expect(container.querySelector("path[fill^='url(']")).not.toBeNull();
  });
});

describe("Sankey squeezed hard", () => {
  it("shortens every label to its column and keeps the names whole on hover", () => {
    width = 140;
    const { container } = render(
      <Sankey
        aria-label="Routes"
        nodes={[
          { id: "a", label: "checkout-web-production" },
          { id: "b", label: "claude-sonnet-4-5-20250929" },
          { id: "c", label: "Anthropic" },
        ]}
        links={[
          { source: "a", target: "b", value: 10 },
          { source: "b", target: "c", value: 10 },
        ]}
      />,
    );
    const labels = [...container.querySelectorAll("text")];
    expect(labels.some((t) => t.firstChild?.textContent?.endsWith("…"))).toBe(true);
    expect(labels.every((t) => t.querySelector("title"))).toBe(true);
  });
});

describe("Sparkline at full width", () => {
  it("fills its width from edge to edge, the newest value marked", () => {
    const { container, rerender } = render(<Sparkline aria-label="Requests" fluid values={[1, 3, 2]} color="var(--k-viz-3)" />);
    expect(container.querySelector("svg")).toHaveAttribute("width", "100%");
    expect(container.querySelector("[data-line]")?.getAttribute("d")).toMatch(/^M0,/);
    expect(container.querySelector("[data-dot] path")?.getAttribute("d")).toMatch(/^M240 /);
    rerender(<Sparkline aria-label="Requests" fluid values={[4]} />);
    expect(container.querySelector("[data-dot] path")?.getAttribute("d")).toMatch(/^M240 /);
  });
});

describe("Donut with a long total", () => {
  it("steps the total down a size until it fits the ring", () => {
    vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockImplementation(function (this: HTMLElement) {
      return this.className.includes("text-body-lg") ? 80 : 400;
    });
    render(<Donut aria-label="Spend" slices={[{ id: "a", label: "Checkout", value: 2_222_222.21 }]} formatValue={(v) => `$${v.toFixed(2)}`} />);
    expect(screen.getAllByText("$2222222.21")[0]).toHaveClass("text-body-lg");
  });
});
