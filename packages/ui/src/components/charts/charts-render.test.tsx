import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { BarChart, TimeseriesChart } from "@logicplanes/taso/charts";
import { formatTokens, setFormatLocale } from "../../format/index.js";

const days = (n: number, start = Date.UTC(2026, 0, 1)) => Array.from({ length: n }, (_, i) => start + i * 86_400_000);
const series = (times: number[]) => [
  { id: "gpt-5", label: "gpt-5", points: times.map((t, i) => ({ t, v: 100 + i * 10 })) },
  { id: "claude", label: "Claude Sonnet 4.5", points: times.map((t, i) => ({ t, v: 50 + i })) },
];

beforeEach(() => {
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(640);
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockReturnValue({
    left: 0,
    top: 0,
    width: 640,
    height: 240,
    right: 640,
    bottom: 240,
    x: 0,
    y: 0,
    toJSON: () => ({}),
  } as DOMRect);
});
afterEach(() => vi.restoreAllMocks());

describe("TimeseriesChart", () => {
  it("writes its values on their lines inside the plot, with a date at each end of its steps, for a chart as wide as a phone", () => {
    const [now] = series(days(14));
    const { container } = render(
      <TimeseriesChart
        axis="inside"
        tickAt="points"
        timeZone="UTC"
        aria-label="Requests"
        series={[{ ...now!, points: now!.points.map((p) => ({ ...p, v: p.v * 1000 })) }]}
        formatAxis={formatTokens}
      />,
    );
    const labels = [...container.querySelectorAll("svg text")];
    const values = labels.filter((l) => l.textContent?.endsWith("K"));
    expect(values.length).toBeGreaterThan(1);
    // A line stops before the letters written on it, and nothing is drawn around them that the area would show.
    const written = values[0]!.parentElement!;
    for (const v of values) expect([v.parentElement, v.getAttribute("x"), v.getAttribute("stroke")]).toEqual([written, null, null]);
    const mask = container.querySelector("mask")!;
    expect(mask.querySelector("use")).toHaveAttribute("href", `#${written.id}`);
    expect(container.querySelector("path[stroke-width='2']")).toHaveAttribute("mask", `url(#${mask.id})`);
    expect(labels.some((l) => l.textContent === "0")).toBe(false);
    const dates = labels.filter((l) => /Jan/.test(l.textContent ?? ""));
    expect(dates.map((l) => l.textContent)).toEqual(["4 Jan", "9 Jan", "14 Jan"]);
    expect(dates.at(-1)).toHaveAttribute("text-anchor", "end");
    // The line reaches the edge the values would otherwise take.
    expect(dates.at(-1)).toHaveAttribute("x", "640");
  });
});

describe("compact token counts on charts, in every language", () => {
  it.each([
    ["en", "103M", "100M"],
    ["de", "103\u00a0Mio.", "100\u00a0Mio."],
    ["zh-CN", "1.03亿", "1亿"],
  ])("%s: labels a 103 million bar %s, and the axis line under it %s", (locale, bar, tick) => {
    setFormatLocale(locale);
    const { container } = render(
      <BarChart
        aria-label="Tokens per day"
        categories={["13 Oct", "14 Oct"]}
        series={[{ id: "tokens", label: "Tokens", values: [103_000_000, 51_000_000] }]}
        formatValue={formatTokens}
      />,
    );
    expect(screen.getByRole("cell", { name: bar })).toBeInTheDocument();
    expect([...container.querySelectorAll("svg text")].map((n) => n.textContent)).toContain(tick);
    setFormatLocale("en");
  });
});
