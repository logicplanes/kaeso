import { describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Tabs } from "./tabs.js";
import { InsetContent } from "../../utils/inset.js";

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
  it("draws the focus ring inside the pill, so it never touches the next pill or gets cut by the scroller", () => {
    render(pills);
    for (const tab of screen.getAllByRole("tab")) expect(tab).toHaveClass("focus-ring-inset");
  });
  it("scrolls the selected pill in whole when the row is cut, on a phone's narrow header, and again when another is chosen", async () => {
    const shown: string[] = [];
    const scroll = vi.fn(function (this: HTMLElement) {
      shown.push(this.textContent ?? "");
    });
    Object.defineProperty(HTMLElement.prototype, "scrollIntoView", { configurable: true, value: scroll });
    const user = userEvent.setup();
    render(
      <Tabs variant="pill" defaultValue="breakdown">
        <Tabs.List aria-label="Analytics views">
          <Tabs.Tab value="overview">Overview</Tabs.Tab>
          <Tabs.Tab value="breakdown">Breakdown</Tabs.Tab>
        </Tabs.List>
      </Tabs>,
    );
    expect(shown).toEqual(["Breakdown"]);
    expect(scroll).toHaveBeenCalledWith({ block: "nearest", inline: "nearest" });
    await user.click(screen.getByRole("tab", { name: "Overview" }));
    await waitFor(() => expect(shown.at(-1)).toBe("Overview"));
    delete (HTMLElement.prototype as { scrollIntoView?: unknown }).scrollIntoView;
  });
});

describe("Tabs", () => {
  it("leaves underline tabs inside the column with the first label on the content edge", () => {
    render(<InsetContent>{underline}</InsetContent>);
    expect(screen.getByRole("tablist").className).not.toMatch(/(^|\s)-m[xl]?-\d+/);
    expect(screen.getByRole("tablist")).toHaveClass("gap-24");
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
  it("draws the indicator as a square rule on the list's hairline", () => {
    const { container } = render(underline);
    expect(container.querySelector(".bg-ink")).not.toHaveClass("rounded-pill");
    expect(screen.getByRole("tablist")).toHaveClass("hairline-b-strong");
  });
});
