import { afterEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { TableOfContents, KAESO_TABLE_OF_CONTENTS_VARIANTS } from "./toc.js";

const items = [
  { id: "installation", label: "Installation" },
  { id: "usage", label: "Usage" },
  { id: "sizes", label: "Sizes", depth: 1 as const },
];

describe("TableOfContents", () => {
  it("names the list by its title and fills the heading being read, the others grey", () => {
    render(<TableOfContents items={items} active="usage" />);
    const nav = screen.getByRole("navigation", { name: "On this page" });
    const current = screen.getByRole("link", { name: "Usage" });
    expect(nav).toContainElement(current);
    expect(current).toHaveAttribute("aria-current", "location");
    expect(current).toHaveClass("bg-fill-2", "text-fg");
    const other = screen.getByRole("link", { name: "Installation" });
    expect(other).not.toHaveAttribute("aria-current");
    expect(other).toHaveClass(...KAESO_TABLE_OF_CONTENTS_VARIANTS.state.default.classes.split(" "));
    expect(other).toHaveClass("text-fg-secondary");
  });
  it("starts a subheading further in, its row as wide as the others", () => {
    render(<TableOfContents items={items} active="installation" />);
    expect(screen.getByRole("link", { name: "Sizes" })).toHaveClass("ps-20");
    expect(screen.getByRole("link", { name: "Usage" })).not.toHaveClass("ps-20");
  });
  it("gives a finger rows of 44px, on a phone with words to match", () => {
    render(<TableOfContents items={items} />);
    for (const link of screen.getAllByRole("link")) expect(link).toHaveClass("coarse:min-h-44", "phone:text-touch");
  });
  it("scrolls its own list when it is taller than the window, and lets the wheel on to the page", () => {
    const { container } = render(<TableOfContents items={items} active="usage" />);
    expect(container.querySelector("nav")).toHaveClass("toc-limits");
    expect(screen.getByRole("list")).toHaveClass("min-h-0", "overflow-y-auto", "scroll-fade-y");
    expect(screen.getByRole("list")).not.toHaveClass("overscroll-contain");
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

describe("the heading being read", () => {
  const WINDOW = 1000;
  // Where each heading stands on a page of 1,600px, in a window of 1,000: the last can't come up to its top.
  const at: Record<string, number> = { installation: 100, usage: 340, sizes: 1300 };
  let scrolled = 0;
  function page() {
    vi.stubGlobal("innerHeight", WINDOW);
    vi.spyOn(document.documentElement, "scrollHeight", "get").mockReturnValue(1600);
    vi.spyOn(document.documentElement, "clientHeight", "get").mockReturnValue(WINDOW);
    vi.spyOn(document.documentElement, "scrollTop", "get").mockImplementation(() => scrolled);
    vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: Element) {
      return { top: (at[this.id] ?? 0) - scrolled } as DOMRect;
    });
    render(
      <>
        {items.map((i) => (
          <h2 key={i.id} id={i.id}>
            {i.label} of it
          </h2>
        ))}
        <TableOfContents items={items} />
      </>,
    );
  }
  const scrollTo = async (top: number) => {
    scrolled = top;
    document.dispatchEvent(new Event("scroll"));
    await act(() => new Promise((done) => requestAnimationFrame(done)));
  };
  const marked = () =>
    screen
      .getAllByRole("link")
      .filter((l) => l.hasAttribute("aria-current"))
      .map((l) => l.textContent);
  afterEach(() => {
    scrolled = 0;
    at.usage = 340;
    location.hash = "";
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("is the last one that came up to a third of the window, and the last of all at the page's end", async () => {
    page();
    expect(marked()).toEqual(["Installation"]);
    await scrollTo(50);
    expect(marked()).toEqual(["Usage"]);
    await scrollTo(600);
    expect(marked()).toEqual(["Sizes"]);
  });
  it("is the one that was pressed, though a short section leaves the next one over the line as well", async () => {
    page();
    await userEvent.click(screen.getByRole("link", { name: "Installation" }));
    location.hash = "installation";
    await scrollTo(76);
    expect(marked()).toEqual(["Installation"]);
    await scrollTo(130);
    expect(marked()).toEqual(["Usage"]);
  });
  it("is the one that was pressed at the page's end, where none can come up any more", async () => {
    page();
    location.hash = "usage";
    at.usage = 1100;
    await scrollTo(600);
    expect(marked()).toEqual(["Usage"]);
    await scrollTo(590);
    expect(marked()).toEqual(["Installation"]);
  });
  it("is marked at once by a press, but not by one that opens a new tab", async () => {
    page();
    const link = screen.getByRole("link", { name: "Sizes" });
    link.addEventListener("click", (e) => e.preventDefault());
    const user = userEvent.setup();
    await user.keyboard("{Control>}");
    await user.click(link);
    await user.keyboard("{/Control}");
    expect(marked()).toEqual(["Installation"]);
    await user.click(link);
    expect(marked()).toEqual(["Sizes"]);
  });
  it("reads an address that names no heading, or nothing readable, as none", async () => {
    page();
    location.hash = "%E0%A4%A";
    await scrollTo(50);
    expect(marked()).toEqual(["Usage"]);
  });
});

describe("a list taller than the window", () => {
  it("keeps the heading being read in sight, clear of its faded edges and with its neighbour", () => {
    const many = Array.from({ length: 30 }, (_, i) => ({ id: `h${i}`, label: `Heading ${i}` }));
    const { rerender } = render(<TableOfContents items={many} active="h0" />);
    const list = screen.getByRole("list");
    vi.spyOn(list, "scrollHeight", "get").mockReturnValue(900);
    vi.spyOn(list, "clientHeight", "get").mockReturnValue(300);
    screen.getAllByRole("listitem").forEach((row, i) => {
      vi.spyOn(row, "offsetTop", "get").mockReturnValue(i * 30);
      vi.spyOn(row, "offsetHeight", "get").mockReturnValue(30);
    });
    rerender(<TableOfContents items={many} active="h5" />);
    expect(list.scrollTop).toBe(0);
    rerender(<TableOfContents items={many} active="h9" />);
    expect(list.scrollTop).toBe(30);
    rerender(<TableOfContents items={many} active="h20" />);
    expect(list.scrollTop).toBe(360);
    rerender(<TableOfContents items={many} active="h12" />);
    expect(list.scrollTop).toBe(330);
    vi.restoreAllMocks();
  });
});
