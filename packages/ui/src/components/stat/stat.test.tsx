import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import { Delta, deltaLabel, pointsLabel } from "./delta.js";
import { englishText } from "../../i18n/context.js";
import { Stat, StatGroup, statGridFit, statGridLayout } from "./stat.js";

describe("a tile Stat", () => {
  it("keeps room for a trend only when it has one, loading or drawn", () => {
    render(
      <StatGroup aria-label="Usage">
        <Stat variant="tile" label="Requests" value="334" detail="11 a day on average" />
        <Stat variant="tile" label="Tokens" value="27.2K" trend={[]} />
        <Stat variant="tile" label="Cost" value="$0.09" trend={[1, 3, 2]} />
      </StatGroup>,
    );
    const [plain, loading, drawn] = screen.getAllByRole("listitem");
    expect(plain?.children).toHaveLength(3);
    expect(loading?.children).toHaveLength(4);
    expect(drawn?.children).toHaveLength(4);
    expect(screen.getByLabelText("Cost per day")).toBeInTheDocument();
  });
  it("sets the number at the plate's head and what it counts at its foot, over a rule, as kaeso.app sets its figures", () => {
    render(
      <StatGroup aria-label="Usage">
        <Stat variant="tile" label="Requests" value="12,480" detail="vs. the previous 7 days" />
      </StatGroup>,
    );
    const tile = screen.getByRole("listitem");
    expect(tile).toHaveClass("figure-plate", "rounded-group");
    expect(tile.firstElementChild).toHaveTextContent("Requests");
    expect(screen.getByText("Requests")).toHaveClass("order-last", "mt-auto", "rule-t", "font-medium");
    expect(screen.getByRole("list", { name: "Usage" })).toHaveClass("gap-8");
    expect(screen.getByRole("list", { name: "Usage" })).not.toHaveClass("bg-line");
  });
});

describe("a tile Stat while loading", () => {
  it("shows the tile's shape at its final height instead of a number, and says it is busy", () => {
    render(
      <StatGroup aria-label="Usage">
        <Stat variant="tile" label="Requests" value="334" detail="vs. the previous 30 days" change={{ value: 0.29 }} trend={[]} loading />
      </StatGroup>,
    );
    const tile = screen.getByRole("listitem");
    expect(tile).toHaveAttribute("aria-busy", "true");
    expect(tile).toHaveTextContent(/^Requests$/);
    expect(tile.children).toHaveLength(4);
    expect(tile.querySelectorAll("[aria-hidden]")).toHaveLength(3);
  });
  it("keeps a plain tile's height and padding while loading: no trend row it won't have", () => {
    const { rerender } = render(
      <StatGroup aria-label="Usage">
        <Stat variant="tile" label="Projects" value="5" loading />
      </StatGroup>,
    );
    const tile = screen.getByRole("listitem");
    expect(tile.children).toHaveLength(3);
    expect(tile).toHaveClass("pb-16");
    rerender(
      <StatGroup aria-label="Usage">
        <Stat variant="tile" label="Projects" value="5" />
      </StatGroup>,
    );
    expect(screen.getByRole("listitem").children).toHaveLength(3);
    expect(screen.getByRole("listitem")).toHaveClass("pb-16");
  });
});

describe("StatGroup", () => {
  it("gives three tiles three columns and never an empty fourth cell", () => {
    render(
      <StatGroup aria-label="Usage">
        <Stat variant="tile" label="Requests" value="12" />
        <Stat variant="tile" label="Tokens" value="1.2K" />
        <Stat variant="tile" label="Errors" value="0" />
      </StatGroup>,
    );
    const grid = screen.getByRole("list", { name: "Usage" });
    expect(grid).toHaveClass("lg:grid-cols-3");
    expect(grid).not.toHaveClass("lg:grid-cols-4");
  });
  it("gives four tiles four columns", () => {
    render(
      <StatGroup aria-label="Usage">
        {["Requests", "Tokens", "Cost", "Errors"].map((l) => (
          <Stat variant="tile" key={l} label={l} value="1" />
        ))}
      </StatGroup>,
    );
    expect(screen.getByRole("list", { name: "Usage" })).toHaveClass("lg:grid-cols-4");
  });
});

const tiles = (n: number) => Array.from({ length: n }, (_, i) => <Stat variant="tile" key={i} label={`Metric ${i + 1}`} value={String(i)} />);

describe("StatGroup rows", () => {
  it("widens the last of five so no cell stays empty, on two columns and on four", () => {
    render(<StatGroup aria-label="Five">{tiles(5)}</StatGroup>);
    const items = screen.getAllByRole("listitem");
    expect(items.at(-1)).toHaveClass("col-span-2", "lg:col-span-4");
    expect(items[0]).not.toHaveClass("col-span-2");
  });
  it("names the change as better or worse by its direction", () => {
    render(<Stat variant="tile" label="Errors" value="0.4%" change={{ value: -0.31, better: "down" }} />);
    const delta = screen.getByText("↓31%").parentElement?.parentElement;
    expect(delta).toHaveClass("text-success-text");
    expect(delta).not.toHaveClass("rounded-pill");
    expect(delta).toHaveTextContent("↓31% better");
  });
  it("says a change is worse in words, not only in red", () => {
    render(<Stat variant="tile" label="Tokens" value="18.4M" change={{ value: -0.04 }} />);
    expect(screen.getByText("↓4.0%").parentElement?.parentElement).toHaveTextContent("↓4.0% worse");
  });
});

describe("StatGroup on a narrow screen", () => {
  it("keeps the largest size while every number fits its tile", () => {
    expect(statGridFit([106, 120, 136, 100], 1100, true)).toEqual({ step: 0, single: false, two: false });
  });
  it("steps every number down together on a phone, where $1,041.13 would be cut short", () => {
    expect(statGridFit([106, 120, 136, 100], 342, false)).toEqual({ step: 1, single: false, two: false });
  });
  it("gives each tile a row when even the smallest size doesn't fit", () => {
    expect(statGridFit([106, 120, 220, 100], 272, false)).toEqual({ step: 0, single: true, two: false });
  });
  it("counts the room of a tile that widens over a short row", () => {
    expect(statGridLayout(3, false)).toEqual({ cols: 2, spans: [1, 1, 2] });
    expect(statGridLayout(5, true)).toEqual({ cols: 4, spans: [1, 1, 1, 1, 4] });
    expect(statGridFit([20, 20, 20, 20], 370, true)).toEqual({ step: 0, single: false, two: true });
    expect(statGridFit([106, 120, 136, 100], 370, true)).toEqual({ step: 0, single: false, two: true });
    expect(statGridFit([60, 60, 240], 342, false)).toEqual({ step: 0, single: false, two: false });
  });
  it("draws the numbers at the grid's step, in a line of the largest size's height", () => {
    render(<Stat variant="tile" label="Cost" value="$1,041.13" />);
    const value = screen.getByText("$1,041.13");
    expect(value).toHaveClass("text-display", "font-medium", "truncate");
    expect(value.parentElement).toHaveClass("h-44");
  });
});

describe("StatGroup with live values", () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });
  const measured = (width: number) => {
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(width);
    vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockImplementation(function (this: HTMLElement) {
      return this.textContent ? this.textContent.length * 15 : 112;
    });
  };
  it("steps every value down when a number grows, and holds that size when it shrinks again at the same width", () => {
    measured(342);
    const grid = (cost: string) => (
      <StatGroup aria-label="Usage">
        <Stat variant="tile" label="Requests" value="18,204" />
        <Stat variant="tile" label="Cost" value={cost} />
      </StatGroup>
    );
    const { rerender } = render(grid("$41.13"));
    const size = () => screen.getByText(/^\$/).className.match(/text-(display|metric|title|title-sm)\b/)?.[1];
    expect(size()).toBe("display");
    rerender(grid("$1,041,213.13"));
    expect(size()).not.toBe("display");
    const stepped = size();
    rerender(grid("$41.13"));
    expect(size()).toBe(stepped);
  });

  it("shows the numbers at full size on a phone once they load, however wide the placeholder was", () => {
    measured(312);
    const grid = (loading: boolean) => (
      <StatGroup aria-label="Numbers">
        <Stat variant="tile" label="Providers" value={loading ? "" : "50"} loading={loading} />
        <Stat variant="tile" label="Models" value={loading ? "" : "2,934"} loading={loading} />
      </StatGroup>
    );
    const { rerender } = render(grid(true));
    rerender(grid(false));
    expect(screen.getByText("50")).toHaveClass("text-display");
    expect(screen.getByText("2,934")).toHaveClass("text-display");
  });

  it("gives a wide number the room of its widened tile while another tile is still loading", () => {
    measured(342);
    const grid = (loading: boolean) => (
      <StatGroup aria-label="Numbers">
        <Stat variant="tile" label="Providers" value={loading ? "" : "5"} loading={loading} />
        <Stat variant="tile" label="Models" value="12" />
        <Stat variant="tile" label="Spend" value="$1,041,213.13" />
      </StatGroup>
    );
    const { rerender } = render(grid(true));
    rerender(grid(false));
    expect(screen.getByText("$1,041,213.13")).toHaveClass("text-display");
  });

  it("keeps the columns it will have once loaded while its tiles load", () => {
    measured(600);
    vi.stubGlobal("matchMedia", (query: string) => ({ matches: true, media: query, addEventListener() {}, removeEventListener() {} }));
    const grid = (loading: boolean) => (
      <StatGroup aria-label="Numbers">
        {["Requests", "Tokens", "Cost", "Errors"].map((l) => (
          <Stat variant="tile" key={l} label={l} value={loading ? "" : "1"} loading={loading} />
        ))}
      </StatGroup>
    );
    const { rerender } = render(grid(true));
    const list = screen.getByRole("list", { name: "Numbers" });
    expect(list).toHaveClass("grid-cols-2");
    expect(list).not.toHaveClass("lg:grid-cols-4");
    rerender(grid(false));
    expect(list).toHaveClass("grid-cols-2");
    expect(list).not.toHaveClass("lg:grid-cols-4");
  });
});

describe("Stat figures", () => {
  it("sets a model's name as written and a number in tabular figures", () => {
    render(
      <>
        <Stat value="gpt-5-mini" />
        <Stat value="1,204" />
        <Stat variant="tile" label="Top model" value="o3-mini" />
      </>,
    );
    expect(screen.getByText("gpt-5-mini")).not.toHaveClass("tabular");
    expect(screen.getByText("1,204")).toHaveClass("tabular");
    expect(screen.getByText("o3-mini")).not.toHaveClass("tabular");
  });
});

describe("Delta", () => {
  it("says 100% less only where nothing is left", () => {
    expect([-1, -0.996, -0.994, 0.996].map((v) => deltaLabel(v, englishText, "en"))).toEqual(["↓100%", "↓>99%", "↓99%", "↑100%"]);
  });

  it("writes a share's change in points, in the reader's language", () => {
    const { container, rerender } = render(<Delta unit="points" better="down" value={-0.0003} />);
    expect(container).toHaveTextContent("↓0.03 pt better");
    rerender(<Delta unit="points" better="down" value={0.0214} />);
    expect(container).toHaveTextContent("↑2.1 pt worse");
    expect(pointsLabel(-0.0003, englishText, "de")).toBe("↓0,03 pt");
  });
});
