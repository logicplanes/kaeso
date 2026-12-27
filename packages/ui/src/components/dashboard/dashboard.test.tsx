import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { CellHeader, CellInset, Dashboard, DashboardCell, Readout } from "./dashboard.js";
import { Legend } from "./legend.js";
import { RankList } from "./rank-list.js";
import { Dialog } from "../dialog/dialog.js";
import { MetricTabs } from "./metric-tabs.js";
import { Delta } from "../stat/delta.js";
import { Stat, StatGroup } from "../stat/stat.js";
import { ModelCard } from "./model-card.js";

const tabs = [
  { id: "requests", label: "Requests", value: "59,415", change: { value: 0.17 }, detail: "vs. prior 30 days" },
  { id: "tokens", label: "Tokens", value: "137.1M" },
  { id: "errors", label: "Error rate", value: "0.7%", change: { value: 0.23, better: "down" as const }, detail: "412 failed" },
];

describe("MetricTabs", () => {
  it("names each metric and marks the chosen one", () => {
    render(<MetricTabs aria-label="Metric to chart" items={tabs} value="requests" onValueChange={() => {}} />);
    expect(screen.getByRole("tab", { name: "Requests" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("tab", { name: "Error rate" })).toHaveAttribute("aria-selected", "false");
  });
  it("moves between totals with the arrow keys, Home and End", () => {
    const pick = vi.fn();
    render(<MetricTabs aria-label="Metric to chart" items={tabs} value="requests" onValueChange={pick} />);
    const first = screen.getByRole("tab", { name: /Requests/ });
    fireEvent.keyDown(first, { key: "ArrowRight" });
    expect(pick).toHaveBeenLastCalledWith("tokens");
    fireEvent.keyDown(first, { key: "ArrowLeft" });
    expect(pick).toHaveBeenLastCalledWith("errors");
    fireEvent.keyDown(first, { key: "End" });
    expect(pick).toHaveBeenLastCalledWith("errors");
    fireEvent.keyDown(first, { key: "Home" });
    expect(pick).toHaveBeenLastCalledWith("requests");
    fireEvent.keyDown(first, { key: "a" });
    expect(pick).toHaveBeenCalledTimes(4);
    fireEvent.click(screen.getByRole("tab", { name: /Tokens/ }));
    expect(pick).toHaveBeenLastCalledWith("tokens");
  });
  it("shows the chosen total alone, large, with its change and note, and keeps its room while loading", () => {
    const at = (value: string, loading = false) => (
      <MetricTabs aria-label="Metric to chart" items={tabs} value={value} onValueChange={() => {}} loading={loading} />
    );
    const { container, rerender } = render(at("requests", true));
    const headline = () => container.querySelector("[data-metric-headline]");
    expect(headline()).not.toHaveTextContent("59,415");
    expect(headline()).toHaveClass("h-44");
    rerender(at("requests"));
    expect(headline()).toHaveTextContent("59,415↑17% bettervs. prior 30 days");
    expect(headline()).toHaveClass("h-44");
    rerender(at("errors"));
    expect(headline()).toHaveTextContent("0.7%↑23% worse412 failed");
    expect(headline()).not.toHaveTextContent("59,415");
  });
});

describe("MetricTabs, with their figures", () => {
  const show = (props: { items?: typeof tabs; loading?: boolean; onValueChange?: (id: string) => void } = {}) =>
    render(<MetricTabs figures aria-label="Metric to chart" items={tabs} value="requests" onValueChange={() => {}} {...props} />);
  it("shows every total under its name, with its change and note, and moves with the arrow keys", () => {
    const pick = vi.fn();
    show({ onValueChange: pick });
    const [requests, tokens, errors] = screen.getAllByRole("tab");
    expect(requests).toHaveTextContent("Requestsvs. prior 30 days59,415↑17% better");
    expect(tokens).toHaveTextContent(/^Tokens137\.1M$/);
    expect(errors).toHaveTextContent("0.7%");
    expect(requests).toHaveAttribute("tabindex", "0");
    expect(errors).toHaveAttribute("tabindex", "-1");
    fireEvent.keyDown(requests!, { key: "ArrowLeft" });
    expect(pick).toHaveBeenLastCalledWith("errors");
    fireEvent.click(tokens!);
    expect(pick).toHaveBeenLastCalledWith("tokens");
  });
  it("says what a change compares, and nothing while the totals load", async () => {
    const about = "2 Oct to 14 Oct against 18 Sept to 30 Sept";
    const items = [{ ...tabs[0]!, change: { value: 0.17 }, about }, { ...tabs[1]!, about: "Too new to compare" }, tabs[2]!];
    const { unmount } = show({ items });
    await waitFor(() => expect(screen.getByRole("tab", { name: /Requests/ })).toHaveAccessibleDescription(`↑17%: ${about}`));
    expect(screen.getByRole("tab", { name: /Tokens/ })).toHaveAccessibleDescription("Too new to compare");
    expect(screen.getByRole("tab", { name: /Error rate/ })).not.toHaveAccessibleDescription();
    unmount();
    show({ items, loading: true });
    expect(screen.getByRole("tab", { name: "Requests" })).toHaveAttribute("aria-busy", "true");
    expect(screen.getByRole("tab", { name: "Requests" })).not.toHaveAccessibleDescription();
  });
  it("shows every figure's change or none, since they stand beside each other to be compared", () => {
    let narrow = true;
    // The second change has no room beside its figure and stands a line under it.
    vi.spyOn(HTMLElement.prototype, "offsetTop", "get").mockImplementation(function (this: HTMLElement) {
      return narrow && this.matches("[data-change]") && !!this.closest("[role=tab]")?.textContent?.startsWith("Tokens") ? 40 : 0;
    });
    const items = [tabs[0]!, { ...tabs[1]!, change: { value: 0.02 } }];
    const { unmount } = show({ items });
    expect(screen.getByRole("tablist")).toHaveAttribute("data-bare");
    expect(screen.getByRole("tablist")).toHaveClass("data-bare:[&_[data-change]]:invisible");
    unmount();
    narrow = false;
    show({ items });
    expect(screen.getByRole("tablist")).not.toHaveAttribute("data-bare");
    vi.restoreAllMocks();
  });
  const coloured = [
    { ...tabs[0]!, trendColor: "var(--k-viz-1)" },
    { ...tabs[1]!, trendColor: "var(--k-viz-2)" },
    { ...tabs[2]!, trendColor: "var(--k-viz-4)" },
  ];
  const under = (tab: HTMLElement) => tab.querySelector<HTMLElement>("[data-line]");
  it("tells the chosen one by its strength and a line in ink, and by its role, whatever colour its curve has", () => {
    show({ items: coloured });
    const [requests, tokens] = screen.getAllByRole("tab");
    expect(requests).toHaveAttribute("aria-selected", "true");
    expect(screen.getByText("59,415").closest(".text-title")).toHaveClass("text-fg");
    expect(screen.getByText("Requests")).toHaveClass("text-fg");
    expect(screen.getByText("137.1M").closest(".text-title")).toHaveClass("text-fg-secondary", "group-hover:text-fg");
    expect(under(requests!)?.style.backgroundColor).toBe("var(--k-ink)");
    expect(under(tokens!)?.style.backgroundColor).toBe("transparent");
    for (const tab of screen.getAllByRole("tab")) expect(tab.className, "no plate, chosen or under the pointer").not.toMatch(/(^|[\s:])bg-(fill|raised)/);
  });
  it("slides one line in ink along a single row, and lets two rows' lines fade instead", () => {
    const { container, rerender } = show({ items: coloured });
    const sliding = () => [...container.querySelectorAll<HTMLElement>("[data-line]")].find((line) => !line.closest("[role=tab]"));
    expect(sliding()).toHaveClass("@max-figures:hidden");
    expect(sliding()).toHaveClass("bg-ink");
    const before = sliding();
    rerender(<MetricTabs figures aria-label="Metric to chart" items={coloured} value="errors" onValueChange={() => {}} />);
    expect(sliding(), "the same line").toBe(before);
    expect(sliding()?.style.backgroundColor).toBe("");
    for (const tab of screen.getAllByRole("tab")) expect(under(tab), "fades by its colour").toHaveClass("@figures:hidden", "transition-control");
    expect(under(screen.getByRole("tab", { name: /Error rate/ }))?.style.backgroundColor).toBe("var(--k-ink)");
  });
  it("gives an odd number's last the form of the others, in a row whose rule runs across", () => {
    const { container } = show();
    const [, second, last] = screen.getAllByRole("tab");
    expect(last?.className).toBe(second?.className);
    expect([...last!.children].map((part) => part.className)).toEqual([...second!.children].map((part) => part.className));
    expect(container.querySelectorAll("[aria-hidden].bg-line"), "one rule under each of two rows").toHaveLength(2);
  });
  it("has its line under the chosen one while the totals load, over bars in one colour", () => {
    show({ items: coloured, loading: true });
    const [requests, tokens] = screen.getAllByRole("tab");
    expect(under(requests!)?.style.backgroundColor).toBe("var(--k-ink)");
    const bar = (tab: HTMLElement) => tab.querySelector(".animate-skeleton")?.className;
    expect(bar(requests!)).toBe(bar(tokens!));
  });
  it("makes the rule stronger under the pointer, and only below a figure that isn't chosen", () => {
    show({ items: coloured });
    const hover = (tab: HTMLElement) => tab.querySelector(".group-hover\\:opacity-100");
    const [requests, tokens] = screen.getAllByRole("tab");
    expect(hover(requests!)).toBeNull();
    expect(hover(tokens!)).toHaveClass("h-1", "opacity-0");
  });
  it("moves with Home and End too", () => {
    const pick = vi.fn();
    show({ onValueChange: pick });
    fireEvent.keyDown(screen.getByRole("tab", { name: /Requests/ }), { key: "End" });
    expect(pick).toHaveBeenLastCalledWith("errors");
    expect(screen.getByRole("tab", { name: /Error rate/ })).toHaveFocus();
    fireEvent.keyDown(screen.getByRole("tab", { name: /Error rate/ }), { key: "Home" });
    expect(pick).toHaveBeenLastCalledWith("requests");
    expect(screen.getByRole("tab", { name: /Requests/ })).toHaveFocus();
  });
});

describe("MetricTabs, as pills", () => {
  it("still fills the chosen one", () => {
    render(<MetricTabs aria-label="Metric to chart" items={tabs} value="requests" onValueChange={() => {}} />);
    expect(screen.getByRole("tab", { name: "Requests" })).toHaveClass("bg-fill-2");
    expect(screen.getByRole("tab", { name: "Tokens" })).toHaveClass("hover:bg-fill-1");
  });
});

it("writes a change in points wherever a change can stand", () => {
  const change = { value: -0.0003, better: "down" as const, unit: "points" as const };
  const tab = { id: "errors", label: "Error rate", value: "0.6%", change };
  const { container, rerender } = render(<Readout value="0.6%" change={change} />);
  const said = () => expect(container).toHaveTextContent("↓0.03 pt better");
  said();
  rerender(<MetricTabs aria-label="Metric" items={[tab]} value="errors" onValueChange={() => {}} />);
  said();
  rerender(<MetricTabs orientation="vertical" aria-label="Metric" items={[tab]} value="errors" onValueChange={() => {}} />);
  said();
  rerender(<MetricTabs figures aria-label="Metric" items={[tab]} value="errors" onValueChange={() => {}} />);
  said();
  rerender(<RankList aria-label="Projects" items={[{ id: "a", label: "Checkout", change }]} />);
  said();
  rerender(
    <StatGroup aria-label="Usage">
      <Stat variant="tile" label="Error rate" value="0.6%" change={change} />
    </StatGroup>,
  );
  said();
});

describe("MetricTabs, stacked", () => {
  const trend = [
    {
      id: "requests",
      label: "Requests",
      value: "59,415",
      change: { value: 0.17 },
      detail: "vs. prior 30 days",
      trend: [1, 3, 2],
      trendLabel: "Requests per day",
      trendColor: "var(--k-viz-1)",
    },
    { id: "tokens", label: "Tokens", value: "137.1M", trend: [4], trendLabel: "Tokens per day" },
    { id: "errors", label: "Error rate", value: <b>0.7%</b>, change: { value: -0.2, better: "down" as const } },
  ];
  it("stacks each total with its trend and moves with the up and down keys", async () => {
    const pick = vi.fn();
    render(<MetricTabs aria-label="Metric to chart" orientation="vertical" items={trend} value="tokens" onValueChange={pick} controls="chart" />);
    expect(screen.getByRole("tablist")).toHaveAttribute("aria-orientation", "vertical");
    const requests = screen.getByRole("tab", { name: /Requests/ });
    expect(requests).toHaveTextContent("Requests↑17% better59,415vs. prior 30 days");
    expect(await screen.findByRole("img", { name: "Requests per day" })).toBeInTheDocument();
    expect(screen.queryByRole("img", { name: "Tokens per day" })).not.toBeInTheDocument();
    expect(screen.getByRole("tab", { name: /Error rate/ })).toHaveTextContent("↓20% better");
    fireEvent.keyDown(requests, { key: "ArrowDown" });
    expect(pick).toHaveBeenLastCalledWith("tokens");
    fireEvent.keyDown(requests, { key: "ArrowUp" });
    expect(pick).toHaveBeenLastCalledWith("errors");
    fireEvent.keyDown(requests, { key: "ArrowRight" });
    expect(pick).toHaveBeenCalledTimes(2);
  });
  it("keeps each stacked total's place while it loads", () => {
    render(<MetricTabs aria-label="Metric to chart" orientation="vertical" items={trend} value="requests" onValueChange={() => {}} loading />);
    const requests = screen.getByRole("tab", { name: /Requests/ });
    expect(requests).toHaveAttribute("aria-busy", "true");
    expect(requests).not.toHaveTextContent("59,415");
    expect(screen.queryByRole("img", { name: "Requests per day" })).not.toBeInTheDocument();
  });
});

describe("Dashboard", () => {
  it("lays cells on one surface with their label and actions", () => {
    render(
      <Dashboard aria-label="Usage in the period">
        <DashboardCell title="Cache hit" actions={<button type="button">Request logs</button>}>
          <Readout value="48%" change={{ value: 0.005 }} detail="62.6M input tokens from cache" />
          <CellInset grow>
            <p>Chart</p>
          </CellInset>
        </DashboardCell>
        <DashboardCell>
          <CellInset>
            <p>Plain</p>
          </CellInset>
        </DashboardCell>
      </Dashboard>,
    );
    expect(screen.getByLabelText("Usage in the period")).toHaveClass("bg-line", "rounded-group");
    expect(screen.getByRole("heading", { name: "Cache hit" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Request logs" })).toBeInTheDocument();
    expect(screen.getByText("48%").parentElement).toHaveClass("text-metric");
    expect(screen.getByText("↑0.5%").parentElement?.parentElement).toHaveTextContent("↑0.5% better");
  });
  it("leaves the last rule to a card's edge where its figures stand alone, except on a phone, and between their rows keeps one", () => {
    const figures = <MetricTabs figures aria-label="Metric" items={tabs} value="requests" onValueChange={() => {}} />;
    const { rerender } = render(<Dashboard surface="cards">{<DashboardCell lead={figures} />}</Dashboard>);
    const rules = () => [...document.querySelectorAll<HTMLElement>(".bg-line.h-1")];
    const last = () => rules().find((rule) => rule.style.bottom === "0%");
    expect(rules()).toHaveLength(2);
    expect(rules().filter((rule) => rule.classList.contains("hidden"))).toEqual([last()]);
    expect(last()).toHaveClass("foot:block");
    rerender(<Dashboard surface="cards">{<DashboardCell lead={figures}>Chart</DashboardCell>}</Dashboard>);
    expect(last()).not.toHaveClass("hidden");
    rerender(<Dashboard>{<DashboardCell lead={figures} />}</Dashboard>);
    expect(last(), "cells that share a surface have no edge of their own").not.toHaveClass("hidden");
  });

  it("keeps nothing free under a lead that stands alone", () => {
    const { rerender } = render(<DashboardCell lead={<p>Totals</p>} />);
    const section = () => screen.getByText("Totals").closest("section") as HTMLElement;
    expect(section()).not.toHaveClass("pb-20");
    expect(section().children).toHaveLength(1);
    rerender(<DashboardCell lead={<p>Totals</p>}>Chart</DashboardCell>);
    expect(section()).toHaveClass("pb-20");
    expect(section()).toHaveTextContent("TotalsChart");
  });

  it("puts a cell's lead above its title", () => {
    render(
      <Dashboard aria-label="Usage in the period" surface="cards">
        <DashboardCell lead={<p>Totals</p>} title="Per day">
          <p>Chart</p>
        </DashboardCell>
      </Dashboard>,
    );
    const title = screen.getByRole("heading", { name: "Per day" });
    expect(screen.getByText("Totals").compareDocumentPosition(title) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
  it("never cuts a cell's title: one that doesn't fit its cell wraps, linked or not, with the chevron after its last word", () => {
    render(
      <Dashboard aria-label="Usage in the period">
        <DashboardCell title="Am stärksten gewachsen, ggü. den 30 Tagen davor" actions={<button type="button">Alle</button>}>
          <p>Rows</p>
        </DashboardCell>
        <DashboardCell title="6 Mitglieder, 1 eingeladen" href="/analytics/members">
          <p>Rows</p>
        </DashboardCell>
      </Dashboard>,
    );
    const plain = screen.getByRole("heading", { name: "Am stärksten gewachsen, ggü. den 30 Tagen davor" });
    expect(plain).toHaveClass("wrap-break-word");
    expect(plain.className).not.toMatch(/truncate/);
    expect(plain.closest("header")).toHaveClass("items-start");
    expect(screen.getByRole("button", { name: "Alle" }).parentElement).toHaveClass("h-24");
    const text = screen.getByText("6 Mitglieder, 1 eingeladen");
    expect(text).toHaveClass("wrap-break-word");
    expect(text.className).not.toMatch(/truncate/);
    expect(screen.getByRole("link", { name: "6 Mitglieder, 1 eingeladen" }).querySelectorAll("svg")).toHaveLength(1);
    expect(text.lastElementChild?.tagName.toLowerCase()).toBe("svg");
  });
  it("spreads its cells over its columns by its own width, not the window's", () => {
    const { rerender } = render(
      <Dashboard aria-label="This organization at a glance" columns={3}>
        <DashboardCell title="Projects" className="@dashboard-3:col-span-2" />
      </Dashboard>,
    );
    const grid = () => screen.getByRole("group", { name: /at a glance|Top usage/ });
    expect(grid().parentElement).toHaveClass("@container");
    expect(grid()).toHaveClass("grid-cols-1", "@dashboard-3:grid-cols-3");
    expect(grid().className).not.toMatch(/(^|\s)(lg|xl):/);
    rerender(
      <Dashboard aria-label="Top usage" columns={2} wideColumns={4}>
        <DashboardCell title="Models" />
      </Dashboard>,
    );
    expect(grid()).toHaveClass("grid-cols-1", "@dashboard-2:grid-cols-2", "@dashboard-4:grid-cols-4");
    expect(grid().className).not.toMatch(/(^|\s)(lg|xl):/);
  });
  it("gives a cell's title link a finger-sized hit area on a touch screen", () => {
    render(
      <Dashboard aria-label="Usage in the period">
        <DashboardCell title="Requests" href="/analytics">
          <p>Chart</p>
        </DashboardCell>
      </Dashboard>,
    );
    expect(screen.getByRole("link", { name: "Requests" })).toHaveClass("relative", "tap-target");
  });
  it("keeps a readout's height while it loads, and sets a small one under its label", () => {
    const { rerender } = render(<Readout value="$60.45" loading />);
    expect(screen.queryByText("$60.45")).not.toBeInTheDocument();
    rerender(<Readout size="sm" label="November so far" value="$13.39" unit="USD" />);
    expect(screen.getByText("$13.39").parentElement).toHaveClass("text-title");
    expect(screen.getByText("November so far")).toBeInTheDocument();
    expect(screen.getByText("USD")).toBeInTheDocument();
  });
});

describe("Dashboard headings", () => {
  it("titles its cells one level below the heading above it", () => {
    const { rerender } = render(
      <Dashboard aria-label="Usage">
        <DashboardCell title="Cache hit" />
      </Dashboard>,
    );
    expect(screen.getByRole("heading", { name: "Cache hit", level: 3 })).toBeInTheDocument();
    rerender(
      <Dashboard aria-label="Usage" headingLevel={2}>
        <DashboardCell title="Cache hit" href="/analytics" />
      </Dashboard>,
    );
    expect(screen.getByRole("heading", { name: "Cache hit", level: 2 })).toBeInTheDocument();
  });
});

describe("Readout", () => {
  it("keeps its note's line at every size, loading, with a note and without one, so arriving data moves nothing", () => {
    const line = (c: HTMLElement) => c.firstElementChild?.children[1];
    const { container, rerender } = render(<Readout size="sm" value="gpt-5.4-mini" loading />);
    expect(line(container)).toHaveClass("h-20");
    rerender(<Readout size="sm" value="gpt-5.4-mini" detail="37% of requests" />);
    expect(line(container)).toHaveClass("h-20");
    expect(line(container)).toHaveTextContent("37% of requests");
    rerender(<Readout size="sm" value="—" />);
    expect(line(container)).toHaveClass("h-20");
    expect(line(container)).toBeEmptyDOMElement();
  });

  it("rolls to a new total in place", () => {
    const { rerender } = render(<Readout label="Requests" value="1,204" />);
    rerender(<Readout label="Requests" value="1,205" />);
    expect(screen.getByText("Requests").parentElement).toHaveTextContent("1,205");
  });

  it("writes a name, such as the busiest key, as one kerned word that ends in an ellipsis when it's cut", () => {
    const { container, rerender } = render(<Readout size="sm" value="checkout-web" />);
    expect(screen.getByText("checkout-web")).toHaveClass("truncate");
    expect(screen.getByText("checkout-web")).not.toHaveClass("tabular");
    expect(container.querySelector("[data-char]")).toBeNull();
    rerender(<Readout size="sm" value="$55.09" />);
    expect(container.querySelector("[data-char]")).not.toBeNull();
  });
});

describe("RankList", () => {
  it("puts its words under the title in a dialog and on a phone, where the rows' own padding would push them in", () => {
    const list = <RankList aria-label="Models" items={[{ id: "a", label: "Claude Opus 5.6" }]} />;
    const { rerender } = render(list);
    expect(screen.getByRole("list")).toHaveClass("foot:-mx-12");
    expect(screen.getByRole("list")).not.toHaveClass("-mx-12");
    rerender(
      <Dialog open title="New models">
        {list}
      </Dialog>,
    );
    expect(screen.getByRole("list")).toHaveClass("-mx-12");
  });
  const items = [
    { id: "a", label: "Claude Haiku 5.5", value: "31,629", secondary: "53%", share: 0.53 },
    { id: "b", label: "GPT-5.4 mini", value: "4,655", secondary: "8%", share: 0.08 },
  ];
  it("shares its cell's height among the rows when it fills it, and keeps no empty ones", () => {
    const { container } = render(<RankList fill aria-label="Projects" loading={false} rows={5} items={[{ id: "a", label: "Checkout", value: "3" }]} />);
    expect(screen.getByRole("list", { name: "Projects" })).toHaveClass("flex-1");
    expect(screen.getByRole("listitem")).toHaveClass("flex-1", "max-h-56");
    expect(container.children).toHaveLength(1);
  });
  it("ends the bars earlier in a list that says each row's share, change and value after its name", () => {
    const rows = items.map((i) => ({ ...i, change: "New" }));
    render(<RankList aria-label="Models by requests" items={rows} />);
    expect(screen.getByRole("list").querySelector(".width-motion")!.parentElement).toHaveClass("w-1/2");
  });
  it("draws each row's share of the largest behind its name, ending before the figures, and opens a row", () => {
    const open = vi.fn();
    render(<RankList aria-label="Models by requests" items={items} onOpen={open} />);
    const rows = screen.getAllByRole("button");
    expect(rows[0]).toHaveTextContent("Claude Haiku 5.553%31,629");
    const bars = screen.getByRole("list", { name: "Models by requests" }).querySelectorAll(".width-motion");
    expect((bars[0] as HTMLElement).style.width).toBe("100%");
    expect(bars[0]!.parentElement).toHaveClass("absolute", "w-3/5");
    expect(Number.parseFloat((bars[1] as HTMLElement).style.width)).toBeCloseTo(15.09, 1);
    fireEvent.click(rows[1]!);
    expect(open).toHaveBeenCalledWith("b");
  });
  it("makes a row that leads to a page a link, and still says which was opened", () => {
    const open = vi.fn();
    render(
      <RankList
        aria-label="Models by requests"
        items={[{ ...items[0]!, href: "#haiku" }, items[1]!, { id: "c", label: "GPT-6 Sol", href: "#sol", opens: false }]}
        onOpen={open}
      />,
    );
    const [first] = screen.getAllByRole("link");
    expect(first).toHaveAttribute("href", "#haiku");
    expect(first).toHaveTextContent("Claude Haiku 5.553%31,629");
    fireEvent.click(first!);
    expect(open).toHaveBeenCalledWith("a");
    expect(screen.getByRole("button")).toHaveTextContent("GPT-5.4 mini");
    expect(screen.getAllByRole("link"), "a row that opens nothing isn't one").toHaveLength(1);
  });
  it("leads to a page without being told what to do when a row is chosen", () => {
    render(<RankList aria-label="Models by requests" items={[{ ...items[0]!, href: "#haiku" }, items[1]!]} />);
    expect(screen.getByRole("link")).toHaveAttribute("href", "#haiku");
    expect(screen.queryByRole("button")).toBeNull();
  });
  it("cuts a name given as plain text in its own line instead of letting it wrap over the row under it", () => {
    render(<RankList aria-label="Keys" items={[{ id: "a", label: "checkout-worker-for-the-nightly-batch-in-europe", value: "12" }]} />);
    expect(screen.getByText("checkout-worker-for-the-nightly-batch-in-europe")).toHaveClass("truncate", "min-w-0");
  });
  it("keeps a row's bar under the ring of the row the keyboard is on", () => {
    render(<RankList aria-label="Models by requests" items={items} onOpen={() => {}} />);
    const [row] = screen.getAllByRole("button");
    expect(row).toHaveClass("isolate", "focus-ring-inset");
    expect(row!.querySelector(".width-motion")!.parentElement).toHaveClass("-z-1");
  });
  it("draws no bar for a row with nothing, and still a sliver for one with almost nothing", () => {
    render(<RankList aria-label="Projects" items={[...items, { id: "c", label: "Rare", share: 0.0001 }, { id: "d", label: "Quiet", value: "0", share: 0 }]} />);
    const plates = [...screen.getByRole("list", { name: "Projects" }).querySelectorAll<HTMLElement>(".width-motion")];
    expect(plates.map((p) => p.style.width).slice(2)).toEqual(["1%", "0%"]);
  });

  it("keeps a row that opens nothing plain among rows that open", () => {
    const [first, second] = items;
    render(<RankList aria-label="Models by requests" items={[first!, { ...second!, opens: false }]} onOpen={() => {}} />);
    expect(screen.getAllByRole("button")).toHaveLength(1);
    expect(screen.getByText("GPT-5.4 mini").closest("button")).toBeNull();
  });
  it("is 44px a row on a touch screen, loading as loaded, so nothing moves when the rows come", () => {
    const { rerender } = render(<RankList aria-label="Latest requests" items={items} onOpen={() => {}} />);
    for (const row of screen.getAllByRole("listitem")) expect(row).toHaveClass("min-h-36", "coarse:min-h-44");
    rerender(<RankList aria-label="Latest requests" items={[]} loading />);
    for (const row of screen.getAllByRole("listitem")) expect(row).toHaveClass("min-h-36", "coarse:min-h-44");
  });
  it("shares the cell's height among loading rows as among the real ones", () => {
    const { rerender } = render(<RankList fill aria-label="Projects" items={[]} loading rows={2} />);
    const shape = screen.getAllByRole("listitem")[0]!;
    expect(shape).toHaveClass("flex-1", "max-h-56");
    expect(screen.getByRole("list")).toHaveClass("flex-1");
    rerender(<RankList fill aria-label="Projects" items={items} loading={false} rows={2} />);
    expect(screen.getAllByRole("listitem")[0]).toHaveClass("flex-1", "max-h-56");
  });
  it("keeps the room of its rows while it can load, empty or short, so nothing under it moves when the rows arrive", () => {
    const room = (c: HTMLElement) => c.querySelectorAll("ol > li, div[aria-hidden] > div").length;
    const { container, rerender } = render(<RankList aria-label="Keys" items={[]} loading rows={5} />);
    expect(room(container)).toBe(5);
    rerender(<RankList aria-label="Keys" items={items} loading={false} rows={5} />);
    expect(screen.getAllByRole("listitem")).toHaveLength(2);
    expect(room(container)).toBe(5);
    expect(container.querySelector("div[aria-hidden]"), "no hole under a short list in a dashboard of one column").toHaveClass("@max-dashboard-2:hidden");
    rerender(<RankList aria-label="Keys" items={items} rows={5} />);
    expect(room(container)).toBe(2);
  });
  it("says that it is empty in one line where its first row would be, and keeps the rest of its room while it can load", () => {
    const { container, rerender } = render(<RankList aria-label="Keys" items={[]} loading={false} rows={5} empty="Nothing in this period" />);
    const line = screen.getByText("Nothing in this period");
    expect(line).toHaveClass("min-h-36", "coarse:min-h-44", "text-fg-secondary");
    expect(container.firstElementChild).toBe(line);
    expect(container.querySelectorAll("div[aria-hidden] > div")).toHaveLength(4);
    expect(container.querySelector(".animate-skeleton")).toBeNull();
    rerender(<RankList aria-label="Keys" items={[]} rows={3} empty="Nothing in this period" />);
    expect(container.children).toHaveLength(1);
  });
  it("ends every number at the row's right edge, so values line up between rows", () => {
    render(<RankList aria-label="Models by requests" items={items} />);
    for (const value of ["31,629", "4,655"]) {
      const shown = screen.getByText(value).parentElement!;
      expect(shown).toHaveClass("inline-flex", "justify-end", "min-w-(--k-rank-value)");
    }
    expect(screen.getByRole("list").style.getPropertyValue("--k-rank-value"), "as wide as the longest").toBe("6ch");
  });
  it("ends a value that is a word on the row's right edge too", () => {
    render(<RankList aria-label="Latest requests" items={[{ id: "b", label: "GPT-6 Sol", value: "—" }]} />);
    expect(screen.getByText("—")).toHaveClass("justify-end", "text-end");
  });
  it("gives every row's change a column of its own: neutral, better or worse, or a word", () => {
    render(
      <RankList
        aria-label="Models by failed requests"
        items={[
          { ...items[0]!, change: { value: 0.12, better: "none" } },
          { ...items[1]!, change: { value: -0.3, better: "down" } },
          { id: "c", label: "GPT-6 Sol", value: "12", change: "New" },
          { id: "d", label: "Whisper", value: "2" },
        ]}
      />,
    );
    const rows = screen.getAllByRole("listitem");
    expect(rows[0]).toHaveTextContent("Claude Haiku 5.553%↑12%31,629");
    expect(rows[0]).not.toHaveTextContent(/better|worse/);
    expect(screen.getByText("53%")).toHaveClass("@max-ranking:hidden");
    expect(rows[1]).toHaveTextContent("↓30% better");
    expect(rows[2]).toHaveTextContent("GPT-6 SolNew12");
    expect(rows[3]).toHaveTextContent(/^Whisper2$/);
  });
  it("leaves the name its room in a narrow list: first the share goes, then the change, never a plain row's note", () => {
    const { rerender } = render(<RankList aria-label="Models" items={[{ ...items[0]!, change: "New" }]} />);
    expect(screen.getByText("53%")).toHaveClass("@max-ranking:hidden");
    expect(screen.getByText("New")).toHaveClass("@max-cell-md:hidden");
    rerender(<RankList aria-label="Models" items={[items[0]!]} />);
    expect(screen.getByText("53%")).toHaveClass("@max-cell-md:hidden");
    rerender(<RankList aria-label="Requests" items={[{ id: "a", label: "Claude Haiku 5.5", secondary: "1 h ago" }]} />);
    expect(screen.getByText("1 h ago").className).not.toContain("hidden");
  });
  it("shows plain rows without bars, its loading shape and its empty state", () => {
    const { rerender } = render(<RankList aria-label="Recent errors" items={[{ id: "x", label: "Provider overloaded", secondary: "1 h ago" }]} />);
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
    expect(screen.getByRole("list").querySelector("[aria-hidden]")).toBeNull();
    rerender(<RankList aria-label="Recent errors" items={[]} loading rows={3} />);
    expect(screen.getByRole("list")).toHaveAttribute("aria-busy", "true");
    expect(screen.getAllByRole("listitem")).toHaveLength(3);
    rerender(<RankList aria-label="Recent errors" items={[]} empty="Nothing in this period" />);
    expect(screen.getByText("Nothing in this period")).toBeInTheDocument();
  });

  it("says its rows couldn't load instead of claiming there were none, and loads them again", () => {
    const onRetry = vi.fn();
    const { rerender } = render(<RankList aria-label="Models" items={[]} empty="Nothing in this period" error onRetry={onRetry} />);
    expect(screen.getByRole("alert")).toHaveTextContent("Couldn't load these rows");
    expect(screen.queryByText("Nothing in this period")).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(onRetry).toHaveBeenCalledTimes(1);
    rerender(<RankList aria-label="Models" items={[]} error="Couldn't load the models" />);
    expect(screen.getByRole("alert")).toHaveTextContent("Couldn't load the models");
    expect(screen.queryByRole("button", { name: "Try again" })).not.toBeInTheDocument();
    rerender(<RankList aria-label="Models" items={[{ id: "a", label: "GPT-6 Sol", value: "12" }]} error onRetry={onRetry} />);
    expect(screen.getByText("GPT-6 Sol")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    rerender(<RankList aria-label="Models" items={[]} error loading rows={2} />);
    expect(screen.getByRole("list")).toHaveAttribute("aria-busy", "true");
  });
});

describe("Legend and Delta", () => {
  it("says each series' total and draws the comparison dashed", () => {
    const { container } = render(
      <Legend
        items={[
          { id: "now", label: "This period", value: "59,415", color: "var(--k-viz-1)" },
          { id: "before", label: "vs. prior 30 days", value: "50,819", color: "var(--k-text-tertiary)", dashed: true },
        ]}
      />,
    );
    expect(screen.getAllByRole("listitem")[1]).toHaveTextContent("vs. prior 30 days50,819");
    expect(container.querySelectorAll("line")[1]).toHaveAttribute("stroke-dasharray", "0.1 4.9");
  });
  it("names the series alone when the totals stand elsewhere", () => {
    render(<Legend items={[{ id: "now", label: "This period", color: "var(--k-viz-1)" }]} />);
    expect(screen.getByRole("listitem")).toHaveTextContent(/^This period$/);
  });
  it("writes a change with no better side in the secondary color, without calling it better or worse", () => {
    render(<Delta value={0.18} better="none" />);
    const delta = screen.getByText("↑18%").parentElement?.parentElement;
    expect(delta).toHaveClass("text-fg-secondary");
    expect(delta).toHaveTextContent(/^↑18%$/);
  });
  it("writes no change in the secondary color and says nothing about better or worse", () => {
    render(<Delta value={0} />);
    const delta = screen.getByText("0%").parentElement?.parentElement;
    expect(delta).toHaveClass("text-fg-secondary");
    expect(delta).toHaveTextContent(/^0%$/);
  });
});

describe("dashboard figures", () => {
  it("sets names as written in a model card, a legend and metric tabs, and numbers and dates in tabular figures", () => {
    render(
      <>
        <ModelCard
          mark={null}
          name="GPT-5"
          model="gpt-5"
          facts={[
            { label: "Replaces", value: "gpt-4.1-mini" },
            { label: "Context", value: "400k" },
          ]}
        />
        <Legend items={[{ id: "a", label: "Busiest", value: "claude-haiku-4-5", color: "var(--k-viz-1)" }]} />
        <MetricTabs aria-label="Metric" items={[{ id: "m", label: "Top model", value: "o3-mini" }]} value="m" onValueChange={() => {}} />
        <Readout label="Since" value="13 Oct" />
      </>,
    );
    expect(screen.getByText("gpt-4.1-mini")).not.toHaveClass("tabular");
    expect(screen.getByText("400k")).toHaveClass("tabular");
    expect(screen.getByText("claude-haiku-4-5")).not.toHaveClass("tabular");
    expect(screen.getByText("o3-mini")).not.toHaveClass("tabular");
    expect(screen.getByText("13 Oct").closest(".tabular")).not.toBeNull();
  });

  it("sets its cells apart as cards when asked", () => {
    render(
      <Dashboard aria-label="Reliability" surface="cards">
        <DashboardCell title="Failures by kind">None</DashboardCell>
      </Dashboard>,
    );
    expect(screen.getByRole("group", { name: "Reliability" })).not.toHaveClass("bg-line");
    const cell = screen.getByRole("heading", { name: "Failures by kind" }).closest("section");
    expect(cell).toHaveClass("rounded-group", "shadow-xs");
    expect(screen.getByRole("group", { name: "Reliability" }).parentElement?.innerHTML, "it fills a box with the colour of its text").not.toContain(
      "forced-line",
    );
  });
});

describe("a second line in a cell", () => {
  it("stands as the cell's own does, one heading below it, with its actions", () => {
    render(
      <Dashboard aria-label="Cost" headingLevel={2}>
        <DashboardCell title="Cost">
          <CellHeader sub title="Per day, UTC" actions={<button type="button">View as table</button>} />
        </DashboardCell>
      </Dashboard>,
    );
    const [own, second] = [screen.getByRole("heading", { level: 2, name: "Cost" }), screen.getByRole("heading", { level: 3, name: "Per day, UTC" })];
    expect(second.className).toBe(own.className);
    expect(screen.getByRole("button", { name: "View as table" }).closest("header")).toContainElement(second);
    // What stands at the line's end ends where the cell's words and figures do.
    expect(second.closest("header")).toHaveClass("pr-12");
    expect(screen.getByRole("button", { name: "View as table" }).parentElement).toHaveClass("phone-ends-flush");
  });
});
