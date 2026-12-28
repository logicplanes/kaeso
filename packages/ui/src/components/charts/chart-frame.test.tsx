import { createRef } from "react";
import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ChartFrame, ChartLive, ChartTooltip, Legend, Swatch } from "./core.js";

const table = { columns: ["Day", "Input"], rows: [["2 Oct", 1200]] };
const items = [
  { id: "input", label: "Input", color: "var(--k-data-1)" },
  { id: "cache_read", label: "Cache read", color: "var(--k-data-2)" },
];

describe("ChartFrame", () => {
  it("holds the legend and View as table on one line over the plot, the button at its end, and in the table's view the button alone", async () => {
    const { container } = render(
      <ChartFrame label="Tokens by kind per day" height={200} table={table} legend={<Legend items={items} />}>
        <svg />
      </ChartFrame>,
    );
    expect(screen.getByRole("figure", { name: "Tokens by kind per day" })).toHaveClass("@container");
    const toggle = screen.getByRole("button", { name: "View as table" });
    const legend = screen.getByRole("list", { name: "Legend" });
    const row = toggle.parentElement!;
    expect(row).toContainElement(legend);
    expect(row.lastElementChild).toBe(toggle);
    expect(row).toBe(container.querySelector("figure")!.firstElementChild);
    // An icon says it, as in the header of a card; the words are its name.
    expect(toggle).toHaveTextContent("");

    await userEvent.click(toggle);
    expect(screen.queryByRole("list", { name: "Legend" })).toBeNull();
    expect(screen.getByRole("button", { name: "View as chart" }).parentElement!.children).toHaveLength(1);
    expect(screen.getByRole("button", { name: "View as chart" })).toHaveFocus();
    expect(container.querySelector("table")).not.toBeNull();
  });

  it("keeps a time on one line in its table, however narrow", async () => {
    render(
      <ChartFrame label="Tokens" height={200} table={table}>
        <svg />
      </ChartFrame>,
    );
    await userEvent.click(screen.getByRole("button", { name: "View as table" }));
    expect(screen.getByRole("cell", { name: "2 Oct" })).toHaveClass("whitespace-nowrap");
  });

  it("keeps its table's headings in sight: they stick to the region that scrolls, with no other scroller between", async () => {
    render(
      <ChartFrame label="Tokens" height={200} table={table}>
        <svg />
      </ChartFrame>,
    );
    await userEvent.click(screen.getByRole("button", { name: "View as table" }));
    const region = screen.getByRole("region", { name: "Tokens, table" });
    expect(within(region).getAllByRole("columnheader")[0]).toHaveClass("sticky", "top-0");
    expect(within(region).getByRole("table").parentElement).toBe(region);
  });
});

describe("ChartFrame while it loads", () => {
  it("keeps View as table while the chart loads with nothing to draw yet, and its room once it finished empty", () => {
    const { container, rerender } = render(
      <ChartFrame label="Requests per day" height={200} table={table} legend={<Legend items={items} />} state={{ loading: true, empty: true }}>
        <svg />
      </ChartFrame>,
    );
    expect(screen.getByRole("button", { name: "View as table" })).toBeInTheDocument();
    rerender(
      <ChartFrame label="Requests per day" height={200} table={table} legend={<Legend items={items} />} state={{ empty: true }}>
        <svg />
      </ChartFrame>,
    );
    expect(screen.queryByRole("button", { name: "View as table" })).toBeNull();
    expect(container.querySelector("figure")!.firstElementChild).toHaveClass("min-h-32");
    rerender(
      <ChartFrame label="Requests per day" height={200} table={table} state={{ empty: true }}>
        <svg />
      </ChartFrame>,
    );
    expect(container.querySelector("figure")!.firstElementChild).toHaveClass("min-h-32");
  });
});

describe("ChartFrame states", () => {
  it("gives screen readers no data table for a chart that couldn't load", () => {
    const { container, rerender } = render(
      <ChartFrame label="Requests per day" height={200} table={table}>
        <svg />
      </ChartFrame>,
    );
    expect(container.querySelector("table")).not.toBeNull();
    rerender(
      <ChartFrame label="Requests per day" height={200} table={table} state={{ error: true, onRetry: () => {} }}>
        <svg />
      </ChartFrame>,
    );
    expect(screen.getByRole("alert")).toHaveTextContent("Couldn't load this chart");
    expect(container.querySelector("table")).toBeNull();
  });

  it("keeps the screen readers' table out of the tab order, however narrow its hidden box", () => {
    const wide = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(600);
    const { container } = render(
      <ChartFrame label="Requests per day" height={200} table={table}>
        <svg />
      </ChartFrame>,
    );
    wide.mockRestore();
    const hidden = container.querySelector(".sr-only")!;
    expect(hidden.querySelector("table")).not.toBeNull();
    expect(hidden.querySelector("[tabindex]")).toBeNull();
    expect(screen.queryByRole("group", { name: "Table, scrolls sideways" })).toBeNull();
  });
});

describe("chart parts", () => {
  it("forward their refs to their root elements", () => {
    const frame = createRef<HTMLElement>();
    const legend = createRef<HTMLUListElement>();
    const swatch = createRef<HTMLSpanElement>();
    const tooltip = createRef<HTMLDivElement>();
    const live = createRef<HTMLDivElement>();
    render(
      <ChartFrame
        ref={frame}
        label="Requests per day"
        height={120}
        legend={<Legend ref={legend} items={[{ id: "ok", label: "Succeeded", color: "var(--k-viz-1)" }]} />}
      >
        <Swatch ref={swatch} color="var(--k-viz-2)" />
        <ChartTooltip
          ref={tooltip}
          x={10}
          y={10}
          width={400}
          heading="12 Oct"
          rows={[{ id: "ok", label: "Succeeded", color: "var(--k-viz-1)", value: "1,204" }]}
          visible
        />
        <ChartLive ref={live}>12 Oct: Succeeded 1,204</ChartLive>
      </ChartFrame>,
    );
    expect(frame.current).toBe(screen.getByRole("figure", { name: "Requests per day" }));
    expect(legend.current).toBe(screen.getByRole("list", { name: "Legend" }));
    expect(swatch.current).toHaveAttribute("aria-hidden");
    expect(swatch.current).toHaveClass("size-10", "rounded-bar");
    expect(tooltip.current).toHaveTextContent("12 Oct");
    expect(tooltip.current).toHaveAttribute("role", "presentation");
    expect(live.current).toHaveAttribute("aria-live", "polite");
    expect(live.current).toHaveTextContent("12 Oct: Succeeded 1,204");
  });
});
