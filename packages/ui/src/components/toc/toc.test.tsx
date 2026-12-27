import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { TableOfContents, KAESO_TABLE_OF_CONTENTS_VARIANTS } from "./toc.js";

const items = [
  { id: "installation", label: "Installation" },
  { id: "usage", label: "Usage" },
  { id: "sizes", label: "Sizes", depth: 1 as const },
];

describe("TableOfContents", () => {
  it("names the list by its title and marks the heading in view at full strength", () => {
    render(<TableOfContents items={items} active="usage" />);
    const nav = screen.getByRole("navigation", { name: "On this page" });
    const current = screen.getByRole("link", { name: "Usage" });
    expect(nav).toContainElement(current);
    expect(current).toHaveAttribute("aria-current", "location");
    expect(current).toHaveClass(KAESO_TABLE_OF_CONTENTS_VARIANTS.state.active.classes);
    expect(screen.getByRole("link", { name: "Installation" })).not.toHaveAttribute("aria-current");
    expect(screen.getByRole("link", { name: "Installation" })).toHaveClass("text-fg-tertiary");
  });
  it("draws a hairline under every row and the ink line under the current one only, kept in forced colours", () => {
    const { container } = render(<TableOfContents items={items} active="usage" />);
    const rows = screen.getAllByRole("listitem");
    for (const row of rows) expect(row).toHaveClass("hairline-b-strong");
    const over = [...container.querySelectorAll(".bg-line")];
    expect(over).toHaveLength(1);
    expect(rows[0]).toContainElement(over[0] as HTMLElement);
    const lines = [...container.querySelectorAll(".bg-ink")];
    expect(lines).toHaveLength(items.length);
    expect(lines.filter((l) => !l.classList.contains("opacity-0"))).toEqual([rows[1]!.querySelector(".bg-ink")]);
    for (const line of lines) expect(line).toHaveClass("forced-line");
  });
  it("starts a subheading's row and its line 12px in, never through a negative margin", () => {
    render(<TableOfContents items={items} active="installation" />);
    expect(screen.getByRole("link", { name: "Sizes" }).parentElement).toHaveClass("ms-12");
    for (const row of screen.getAllByRole("listitem")) expect(row.className).not.toMatch(/(^|\s)-m/);
  });
  it("keeps every row at least 32px tall, 44px under a coarse pointer", () => {
    render(<TableOfContents items={items} />);
    for (const link of screen.getAllByRole("link")) expect(link).toHaveClass("min-h-32", "coarse:min-h-44");
  });
  it("scrolls its own list when it is taller than the window, keeping the page's scroll where it is", () => {
    const { container } = render(<TableOfContents items={items} active="usage" />);
    expect(container.querySelector("nav")).toHaveClass("toc-limits");
    expect(screen.getByRole("list")).toHaveClass("min-h-0", "overflow-y-auto", "overscroll-contain");
  });
  it("folds the list under its title when collapsible, closed until the title is pressed, and marks no heading by itself", async () => {
    render(<TableOfContents items={items} collapsible />);
    const nav = screen.getByRole("navigation", { name: "On this page" });
    const title = screen.getByRole("button", { name: "On this page" });
    expect(nav).toContainElement(title);
    expect(title).toHaveAttribute("aria-expanded", "false");
    await userEvent.click(title);
    expect(title).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("link", { name: "Usage" })).toBeVisible();
    for (const link of screen.getAllByRole("link")) expect(link).not.toHaveAttribute("aria-current");
    expect(screen.getByRole("list")).not.toHaveClass("overflow-y-auto");
  });
});
