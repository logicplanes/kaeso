import { afterEach, describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { FilterRow } from "./filter-row.js";
import { Tabs } from "../tabs/tabs.js";
import { Button } from "../button/button.js";
import { matchesOn } from "../../../test/screen.js";
import { InsetContent } from "../../utils/inset.js";
import { icons } from "../../icons/vocabulary.js";

function Row() {
  return (
    <FilterRow
      data-testid="row"
      tabs={
        <Tabs variant="pill" defaultValue="all">
          <Tabs.List aria-label="State">
            <Tabs.Tab value="all">All</Tabs.Tab>
            <Tabs.Tab value="active">Active</Tabs.Tab>
            <Tabs.Tab value="suspended">Suspended</Tabs.Tab>
          </Tabs.List>
        </Tabs>
      }
    >
      <Button size="sm">Every preset</Button>
      <Button size="sm">Every project</Button>
    </FilterRow>
  );
}

describe("FilterRow", () => {
  it("puts the tabs first and the filters in their own toolbar", () => {
    render(<Row />);
    const toolbar = screen.getByRole("toolbar", { name: "Filters" });
    expect(toolbar).toContainElement(screen.getByRole("button", { name: "Every preset" }));
    expect(toolbar).not.toContainElement(screen.getByRole("tablist"));
    expect(screen.getByRole("tablist").compareDocumentPosition(toolbar) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
  it("on a phone, gives the filters the whole line under the tabs, so a search can fill what the other filters leave", () => {
    render(<Row />);
    expect(screen.getByRole("toolbar", { name: "Filters" })).toHaveClass("max-sm:w-full", "max-w-full");
  });
  it("moves across the filters with Left and Right, and leaves the tabs' arrows to the tabs", async () => {
    render(<Row />);
    screen.getByRole("button", { name: "Every preset" }).focus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Every project" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Every preset" })).toHaveFocus();
    screen.getByRole("tab", { name: "All" }).focus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("tab", { name: "Active" })).toHaveFocus();
  });
  it("takes the settings rhythm in a padded column", () => {
    const { rerender } = render(<Row />);
    expect(screen.getByTestId("row")).toHaveClass("px-gutter");
    rerender(
      <InsetContent>
        <Row />
      </InsetContent>,
    );
    expect(screen.getByTestId("row")).toHaveClass("pt-16", "pb-16");
    expect(screen.getByTestId("row")).not.toHaveClass("px-gutter");
  });
  it("has no toolbar without filters", () => {
    render(<FilterRow tabs={<span>Tabs</span>} />);
    expect(screen.queryByRole("toolbar")).not.toBeInTheDocument();
  });
});

describe("FilterRow's action", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  // The filters' box needs `needs` px on one line, the tabs `tabs`; the whole action takes 150 of the row, its icon 32.
  function layout(room: { width: number; needs?: number; tabs?: number }, window = 480) {
    vi.stubGlobal("matchMedia", (media: string) => ({
      matches: matchesOn({ width: window }, media),
      media,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
    }));
    const resized: ResizeObserverCallback[] = [];
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(cb: ResizeObserverCallback) {
          resized.push(cb);
        }
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    );
    const left = () => room.width - (screen.queryByText("Invite members") ? 158 : 40);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(() => room.width);
    vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockImplementation(() => (left() < (room.needs ?? 0) ? 76 : 32));
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockImplementation(left);
    vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockImplementation(() => Math.max(left(), room.tabs ?? 0));
    return async (width: number) => {
      room.width = width;
      await act(async () => {
        for (const cb of resized) cb([], {} as ResizeObserver);
        await new Promise((r) => requestAnimationFrame(() => r(undefined)));
      });
    };
  }
  const invite = (
    <Button size="sm" variant="primary" leadingIcon={icons.add}>
      Invite members
    </Button>
  );
  const button = () => screen.getByRole("button", { name: "Invite members" });
  const whole = () => within(button()).queryByText("Invite members") !== null;

  it("comes and goes without drawing the filters anew, whose row without it is one line that wraps", () => {
    const { rerender } = render(
      <FilterRow data-testid="row">
        <input aria-label="Search" />
      </FilterRow>,
    );
    const search = screen.getByRole("textbox", { name: "Search" });
    expect(screen.getByTestId("row")).toHaveClass("flex-wrap", "justify-between");
    expect(screen.getByRole("toolbar").parentElement).toHaveClass("contents");
    rerender(
      <FilterRow data-testid="row" action={invite}>
        <input aria-label="Search" />
      </FilterRow>,
    );
    expect(screen.getByRole("textbox", { name: "Search" })).toBe(search);
    expect(screen.getByTestId("row")).not.toHaveClass("flex-wrap");
  });
  it("stands after the filters, outside their toolbar", () => {
    render(
      <FilterRow action={invite}>
        <Button size="sm">Every role</Button>
      </FilterRow>,
    );
    const toolbar = screen.getByRole("toolbar", { name: "Filters" });
    expect(toolbar).not.toContainElement(button());
    expect(toolbar.compareDocumentPosition(button()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
  it("keeps its icon alone, with its name, where the filters would take a second line, and is whole again with room", async () => {
    const resize = layout({ width: 400, needs: 300 });
    render(<FilterRow action={invite}>filters</FilterRow>);
    expect(whole()).toBe(false);
    await resize(600);
    expect(whole()).toBe(true);
    await resize(600);
    await resize(400);
    expect(whole()).toBe(false);
  });
  it("keeps its name in every wider window, whatever the filters need", () => {
    layout({ width: 400, needs: 300 }, 1240);
    render(<FilterRow action={invite}>filters</FilterRow>);
    expect(whole()).toBe(true);
  });
  it("stays whole beside filters that take a second line either way", () => {
    layout({ width: 300, needs: 300 });
    render(<FilterRow action={invite}>filters</FilterRow>);
    expect(whole()).toBe(true);
  });
  it("keeps its icon alone where the tabs would be cut, even if they still are", () => {
    layout({ width: 300, tabs: 280 });
    render(
      <FilterRow
        action={invite}
        tabs={
          <Tabs variant="pill" defaultValue="all">
            <Tabs.List aria-label="State">
              <Tabs.Tab value="all">All</Tabs.Tab>
            </Tabs.List>
          </Tabs>
        }
      />,
    );
    expect(whole()).toBe(false);
  });
  it("leaves an action without an icon, or that is no button of its own, as it is", () => {
    layout({ width: 300, needs: 200 });
    const { rerender } = render(<FilterRow action={<Button size="sm">Invite members</Button>}>filters</FilterRow>);
    expect(whole()).toBe(true);
    rerender(
      <FilterRow
        action={
          <Button size="sm" leadingIcon={icons.add}>
            <b>Invite members</b>
          </Button>
        }
      >
        filters
      </FilterRow>,
    );
    expect(whole()).toBe(true);
    rerender(<FilterRow action="Invite members">filters</FilterRow>);
    expect(screen.getByText("Invite members")).toBeInTheDocument();
  });
});
