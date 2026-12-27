import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Tabs } from "./tabs.js";
import { InsetContent } from "../../utils/inset.js";
import { LocaleProvider } from "../../i18n/provider.js";
import { PageHeader } from "../page-header/page-header.js";

const pills = (
  <Tabs variant="pill" defaultValue="all">
    <Tabs.List aria-label="Keys">
      <Tabs.Tab value="all">All</Tabs.Tab>
      <Tabs.Tab value="active">Active</Tabs.Tab>
    </Tabs.List>
  </Tabs>
);

const underline = (
  <Tabs defaultValue="a">
    <Tabs.List aria-label="Request">
      <Tabs.Tab value="a">Overview</Tabs.Tab>
      <Tabs.Tab value="b">Response</Tabs.Tab>
    </Tabs.List>
  </Tabs>
);

describe("Tabs with pills", () => {
  it("never pulls the list into the gutter, in a padded column too", () => {
    const { rerender } = render(pills);
    expect(screen.getByRole("tablist").className).not.toMatch(/(^|\s)-m[xl]?-\d+/);
    rerender(<InsetContent>{pills}</InsetContent>);
    expect(screen.getByRole("tablist").className).not.toMatch(/(^|\s)-m[xl]?-\d+/);
  });
  it("keeps room in the scrolling row for each pill's 44px hit area on a touch screen, so the row doesn't cut it to 32px", () => {
    render(pills);
    expect(screen.getByRole("tablist")).toHaveClass("tap-room", "overflow-y-hidden");
    for (const tab of screen.getAllByRole("tab")) expect(tab).toHaveClass("tap-target", "h-32");
  });
  it("draws the focus ring inside the pill, so it never touches the next pill or gets cut by the scroller", () => {
    render(pills);
    for (const tab of screen.getAllByRole("tab")) expect(tab).toHaveClass("focus-ring-inset");
  });
  it("scrolls the selected pill in whole when the row is cut, on a phone's narrow header, and again when another is chosen, scrolling only the row", async () => {
    // jsdom has no layout: a 200px row holding pills 120px wide side by side, the row scrolled by its own scrollLeft.
    const scrolled: number[] = [];
    const rect = (left: number, width: number) => ({ left, right: left + width, width, top: 0, bottom: 36, height: 36, x: left, y: 0, toJSON() {} }) as DOMRect;
    const rects = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      if (this.getAttribute("role") === "tablist") return rect(0, 200);
      const tabs = [...(this.parentElement?.querySelectorAll('[role="tab"]') ?? [])];
      const n = tabs.indexOf(this);
      const list = this.closest('[role="tablist"]') as HTMLElement | null;
      return rect(n * 124 - (list?.scrollLeft ?? 0), 120);
    });
    const widths = [
      vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(372),
      vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(200),
    ];
    const scrollBy = vi.fn(function (this: HTMLElement, o: ScrollToOptions) {
      scrolled.push(o.left ?? 0);
      this.scrollLeft += o.left ?? 0;
    });
    Object.defineProperty(HTMLElement.prototype, "scrollBy", { configurable: true, value: scrollBy });
    const intoView = vi.fn();
    Object.defineProperty(HTMLElement.prototype, "scrollIntoView", { configurable: true, value: intoView });
    const user = userEvent.setup();
    render(
      <Tabs variant="pill" defaultValue="usage">
        <Tabs.List aria-label="Analytics views">
          <Tabs.Tab value="overview">Overview</Tabs.Tab>
          <Tabs.Tab value="breakdown">Breakdown</Tabs.Tab>
          <Tabs.Tab value="usage">Usage</Tabs.Tab>
        </Tabs.List>
      </Tabs>,
    );
    // Usage spans 248 to 368 in a 200px row: the row scrolls until its right edge shows, plus the row's scroll padding.
    expect(scrolled[0]).toBeGreaterThanOrEqual(168);
    await user.click(screen.getByRole("tab", { name: "Overview" }));
    await waitFor(() => expect(scrolled.at(-1)).toBeLessThan(0));
    // The page is never scrolled: no scrollIntoView, which would move every scrolling ancestor.
    expect(intoView).not.toHaveBeenCalled();
    rects.mockRestore();
    for (const w of widths) w.mockRestore();
    delete (HTMLElement.prototype as { scrollBy?: unknown }).scrollBy;
    delete (HTMLElement.prototype as { scrollIntoView?: unknown }).scrollIntoView;
  });
});

describe("Tabs", () => {
  it("keeps the first underlined label on the content edge", () => {
    render(<InsetContent>{underline}</InsetContent>);
    expect(screen.getByRole("tablist")).toHaveClass("gap-24", "tab-rule");
    expect(screen.getByText("Overview").className).not.toMatch(/(^|\s)p[xl]-\d+/);
  });
  it("selects with Enter or Space after arrows move focus", async () => {
    render(underline);
    screen.getByRole("tab", { name: "Overview" }).focus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("tab", { name: "Response" })).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("tab", { name: "Response" })).toHaveAttribute("aria-selected", "true");
  });
  it("keeps the indicator visible in forced colours", () => {
    const { container } = render(underline);
    expect(container.querySelector(".bg-ink")).toHaveClass("forced-line");
  });
  it("draws the indicator as a square rule", () => {
    const { container } = render(underline);
    expect(container.querySelector(".bg-ink")).not.toHaveClass("rounded-pill");
  });
  it("can be reached and moved through by keyboard in a page's header", async () => {
    render(<PageHeader title="Keys" tabs={pills} />);
    await userEvent.tab();
    expect(screen.getByRole("tab", { name: "All" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("tab", { name: "Active" })).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(screen.getByRole("tab", { name: "Active" })).toHaveAttribute("aria-selected", "true");
  });
  it("keeps the focus and the row's place on a page that is drawn anew with every tab", async () => {
    function Page({ view, go }: { view: string; go: (view: string) => void }) {
      return (
        <PageHeader
          title="Analytics"
          tabs={
            <Tabs variant="pill" value={view} onValueChange={go}>
              <Tabs.List aria-label="Views drawn anew">
                <Tabs.Tab value="overview">Overview</Tabs.Tab>
                <Tabs.Tab value="models">Models</Tabs.Tab>
              </Tabs.List>
            </Tabs>
          }
        />
      );
    }
    function App() {
      const [view, setView] = useState("overview");
      return <Page key={view} view={view} go={setView} />;
    }
    render(<App />);
    await userEvent.tab();
    screen.getByRole("tablist").scrollLeft = 90;
    await userEvent.keyboard("{ArrowRight}");
    await userEvent.keyboard("{Enter}");
    const models = screen.getByRole("tab", { name: "Models" });
    expect(models).toHaveAttribute("aria-selected", "true");
    expect(models).toHaveFocus();
    expect(screen.getByRole("tablist").scrollLeft).toBe(90);
    await userEvent.keyboard("{ArrowLeft}");
    expect(screen.getByRole("tab", { name: "Overview" })).toHaveFocus();
  });
  it("writes a count as the page's language does", () => {
    render(
      <LocaleProvider locale="de">
        <Tabs defaultValue="models">
          <Tabs.List aria-label="Models">
            <Tabs.Tab value="models" count={1204}>
              Katalog
            </Tabs.Tab>
          </Tabs.List>
        </Tabs>
      </LocaleProvider>,
    );
    expect(screen.getByRole("tab")).toHaveTextContent("Katalog1.204");
  });
  it("says why a tab is off, at the keyboard too, and doesn't open it", async () => {
    const onValueChange = vi.fn();
    render(
      <Tabs defaultValue="settings" onValueChange={onValueChange}>
        <Tabs.List aria-label="Logging">
          <Tabs.Tab value="settings">Settings</Tabs.Tab>
          <Tabs.Tab value="storage" disabled disabledReason="Only an admin sees the storage.">
            Storage
          </Tabs.Tab>
        </Tabs.List>
      </Tabs>,
    );
    screen.getByRole("tab", { name: "Settings" }).focus();
    await userEvent.keyboard("{ArrowRight}");
    const storage = screen.getByRole("tab", { name: "Storage" });
    expect(storage).toHaveFocus();
    expect(storage).toHaveAttribute("aria-disabled", "true");
    await waitFor(() => expect(storage).toHaveAccessibleDescription("Only an admin sees the storage."));
    await userEvent.keyboard("{Enter}");
    await userEvent.click(storage);
    expect(onValueChange).not.toHaveBeenCalled();
  });
});
