import { createRef, useEffect, useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Toolbar } from "./toolbar.js";
import { FilterChip } from "../filter-chip/filter-chip.js";
import { Segmented } from "../segmented/segmented.js";
import { Tabs } from "../tabs/tabs.js";
import { Button } from "../button/button.js";
import { Input } from "../input/input.js";
import { Combobox } from "../combobox/combobox.js";
import { phone } from "../../../test/phone.js";
import { matchesOn } from "../../../test/screen.js";
import { InsetContent } from "../../utils/inset.js";
import { icons } from "../../icons/vocabulary.js";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

describe("Toolbar.Spacer", () => {
  it("forwards its ref to the space it fills", () => {
    const ref = createRef<HTMLSpanElement>();
    render(
      <Toolbar aria-label="Filters">
        <button type="button">Status</button>
        <Toolbar.Spacer ref={ref} />
        <button type="button">Export CSV</button>
      </Toolbar>,
    );
    expect(screen.getByRole("toolbar", { name: "Filters" })).toContainElement(ref.current);
    expect(ref.current).toHaveClass("flex-1");
    expect(ref.current).toHaveAttribute("aria-hidden");
  });
});

describe("Toolbar keyboard", () => {
  const bar = (
    <>
      <button type="button">Before</button>
      <Toolbar aria-label="Filters">
        <FilterChip property="Status" operator="is" value="2xx" onRemove={() => undefined} />
        <button type="button">Add filter</button>
        <button type="button" disabled>
          Export
        </button>
        <button type="button">Display options</button>
      </Toolbar>
      <button type="button">After</button>
    </>
  );

  it("wraps by default, and with overflow scroll stays one line that scrolls sideways on a phone", () => {
    phone();
    const { rerender } = render(<Toolbar data-testid="bar">Filters</Toolbar>);
    const bar = screen.getByTestId("bar");
    expect(bar).not.toHaveClass("overflow-x-auto");
    rerender(
      <Toolbar data-testid="bar" overflow="scroll">
        Filters
      </Toolbar>,
    );
    expect(bar).toHaveClass("overflow-x-auto", "scroll-fade-x");
    expect(screen.getByRole("toolbar")).toHaveClass("flex-nowrap");
    Object.defineProperty(bar, "scrollWidth", { configurable: true, value: 500 });
    Object.defineProperty(bar, "clientWidth", { configurable: true, value: 300 });
    bar.scrollLeft = 40;
    fireEvent.scroll(bar);
    expect(bar.style.getPropertyValue("--scroll-area-overflow-x-start")).toBe("40px");
    expect(bar.style.getPropertyValue("--scroll-area-overflow-x-end")).toBe("160px");
  });

  it("is one tab stop, and Tab comes back to the control that last had focus", async () => {
    render(bar);
    screen.getByRole("button", { name: "Before" }).focus();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: /Remove/ })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Add filter" })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "After" })).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(screen.getByRole("button", { name: "Add filter" })).toHaveFocus();
  });

  it("walks past a chip's static parts and disabled controls, and wraps at the ends", async () => {
    render(bar);
    screen.getByRole("button", { name: /Remove/ }).focus();
    await userEvent.keyboard("{ArrowRight}{ArrowRight}");
    expect(screen.getByRole("button", { name: "Display options" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: /Remove/ })).toHaveFocus();
    await userEvent.keyboard("{ArrowLeft}");
    expect(screen.getByRole("button", { name: "Display options" })).toHaveFocus();
  });
});

describe("Toolbar with a radio group in it", () => {
  // The value arrives after the first render, as it does when it comes from the address or a request.
  function Bar() {
    const [kind, setKind] = useState<string | undefined>(undefined);
    useEffect(() => setKind("models"), []);
    return (
      <>
        <button type="button">Before</button>
        <Toolbar aria-label="Filter requests">
          <Segmented
            size="sm"
            aria-label="What to show"
            value={kind ?? ""}
            onValueChange={setKind}
            options={[
              { value: "models", label: "Models" },
              { value: "tools", label: "Tools" },
            ]}
          />
          <button type="button">Last 24 hours</button>
          <button type="button">Add filter</button>
        </Toolbar>
        <button type="button">After</button>
      </>
    );
  }

  it("leaves the group its own tab stop and arrow keys, and Tab reaches the toolbar's controls whenever the group was chosen", async () => {
    render(<Bar />);
    expect(await screen.findByRole("radio", { name: "Models", checked: true })).toBeInTheDocument();
    screen.getByRole("button", { name: "Before" }).focus();
    await userEvent.tab();
    expect(screen.getByRole("radio", { name: "Models" })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Last 24 hours" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Add filter" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Last 24 hours" })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "After" })).toHaveFocus();
    await userEvent.tab({ shift: true });
    await userEvent.tab({ shift: true });
    expect(screen.getByRole("radio", { name: "Models" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("radio", { name: "Tools" })).toHaveFocus();
    expect(screen.getByRole("radio", { name: "Tools" })).toBeChecked();
  });
});

describe("Toolbar with fields one types in", () => {
  function Bar() {
    const [query, setQuery] = useState("");
    return (
      <>
        <button type="button">Before</button>
        <Toolbar>
          <Toolbar.Search aria-label="Search tools" value={query} onValueChange={setQuery} />
          <button type="button">Server</button>
          <button type="button">State</button>
          <Combobox aria-label="Actor" options={[{ value: "ada", label: "Ada" }]} />
        </Toolbar>
        <button type="button">After</button>
      </>
    );
  }

  it("leads on from a filled search with Tab, past the button that clears it", async () => {
    render(<Bar />);
    screen.getByRole("button", { name: "Before" }).focus();
    await userEvent.tab();
    const search = screen.getByRole("searchbox", { name: "Search tools" });
    expect(search).toHaveFocus();
    await userEvent.keyboard("weather{ArrowRight}");
    expect(search).toHaveFocus();
    expect(search).toHaveValue("weather");
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Clear search" })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole("button", { name: "Server" })).toHaveFocus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "State" })).toHaveFocus();
    await userEvent.tab();
    expect(screen.getByRole("combobox", { name: "Actor" })).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(screen.getByRole("button", { name: "State" })).toHaveFocus();
  });

  it("empties the search with its button and says so", async () => {
    render(<Bar />);
    const search = screen.getByRole("searchbox", { name: "Search tools" });
    await userEvent.type(search, "weather");
    await userEvent.click(screen.getByRole("button", { name: "Clear search" }));
    expect(search).toHaveValue("");
    expect(search).toHaveFocus();
  });
});

describe("Toolbar's parts", () => {
  const tabs = (
    <Tabs variant="pill" defaultValue="all">
      <Tabs.List aria-label="State">
        <Tabs.Tab value="all">All</Tabs.Tab>
        <Tabs.Tab value="active">Active</Tabs.Tab>
      </Tabs.List>
    </Tabs>
  );

  it("puts the tabs first and the filters in their own toolbar, each with its own arrow keys", async () => {
    render(
      <Toolbar tabs={tabs}>
        <Button size="sm">Every preset</Button>
        <Button size="sm">Every project</Button>
      </Toolbar>,
    );
    const toolbar = screen.getByRole("toolbar", { name: "Filters" });
    expect(toolbar).toContainElement(screen.getByRole("button", { name: "Every preset" }));
    expect(toolbar).not.toContainElement(screen.getByRole("tablist"));
    expect(screen.getByRole("tablist").compareDocumentPosition(toolbar) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    screen.getByRole("button", { name: "Every project" }).focus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("button", { name: "Every preset" })).toHaveFocus();
    screen.getByRole("tab", { name: "All" }).focus();
    await userEvent.keyboard("{ArrowRight}");
    expect(screen.getByRole("tab", { name: "Active" })).toHaveFocus();
  });

  it("has no toolbar without controls", () => {
    const { rerender } = render(<Toolbar tabs={tabs} />);
    expect(screen.queryByRole("toolbar")).not.toBeInTheDocument();
    rerender(<Toolbar tabs={tabs} end={<Button size="sm">Newest</Button>} />);
    expect(screen.getByRole("toolbar")).toContainElement(screen.getByRole("button", { name: "Newest" }));
  });

  it("keeps the end together after the filters, in one row of arrow keys with them, and what is typed when the end goes", async () => {
    const end = (
      <>
        <Button size="sm">Newest</Button>
        <Button size="sm">Display</Button>
      </>
    );
    const search = <Input type="search" aria-label="Search" />;
    const { rerender } = render(<Toolbar end={end}>{search}</Toolbar>);
    const newest = screen.getByRole("button", { name: "Newest" });
    expect(newest.parentElement).toContainElement(screen.getByRole("button", { name: "Display" }));
    expect(newest.parentElement).not.toContainElement(screen.getByRole("searchbox"));
    screen.getByRole("searchbox").focus();
    await userEvent.keyboard("{ArrowRight}");
    expect(newest).toHaveFocus();
    await userEvent.type(screen.getByRole("searchbox"), "ada");
    rerender(<Toolbar>{search}</Toolbar>);
    expect(screen.getByRole("searchbox")).toHaveValue("ada");
  });

  it("takes the settings rhythm in a padded column", () => {
    const { rerender } = render(<Toolbar data-testid="bar" />);
    expect(screen.getByTestId("bar")).toHaveClass("px-gutter", "py-8");
    rerender(
      <InsetContent>
        <Toolbar data-testid="bar" />
      </InsetContent>,
    );
    expect(screen.getByTestId("bar")).toHaveClass("py-16");
    expect(screen.getByTestId("bar")).not.toHaveClass("px-gutter");
  });
});

describe("Toolbar's action", () => {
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

  it("comes and goes without drawing the filters anew", () => {
    const { rerender } = render(
      <Toolbar>
        <input aria-label="Search" />
      </Toolbar>,
    );
    const search = screen.getByRole("textbox", { name: "Search" });
    rerender(
      <Toolbar action={invite}>
        <input aria-label="Search" />
      </Toolbar>,
    );
    expect(screen.getByRole("textbox", { name: "Search" })).toBe(search);
    expect(button()).toBeInTheDocument();
  });
  it("stands after the filters, outside their toolbar", () => {
    render(
      <Toolbar action={invite}>
        <Button size="sm">Every role</Button>
      </Toolbar>,
    );
    const toolbar = screen.getByRole("toolbar", { name: "Filters" });
    expect(toolbar).not.toContainElement(button());
    expect(toolbar.compareDocumentPosition(button()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
  it("keeps its icon alone, with its name, where the filters would take a second line, and is whole again with room", async () => {
    const resize = layout({ width: 400, needs: 300 });
    render(<Toolbar action={invite}>filters</Toolbar>);
    expect(whole()).toBe(false);
    await resize(600);
    expect(whole()).toBe(true);
    await resize(600);
    await resize(400);
    expect(whole()).toBe(false);
  });
  it("keeps its name in every wider window, whatever the filters need", () => {
    layout({ width: 400, needs: 300 }, 1240);
    render(<Toolbar action={invite}>filters</Toolbar>);
    expect(whole()).toBe(true);
  });
  it("stays whole beside filters that take a second line either way", () => {
    layout({ width: 300, needs: 300 });
    render(<Toolbar action={invite}>filters</Toolbar>);
    expect(whole()).toBe(true);
  });
  it("keeps its icon alone where the tabs would be cut, even if they still are", () => {
    layout({ width: 300, tabs: 280 });
    render(
      <Toolbar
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
    const { rerender } = render(<Toolbar action={<Button size="sm">Invite members</Button>}>filters</Toolbar>);
    expect(whole()).toBe(true);
    rerender(
      <Toolbar
        action={
          <Button size="sm" leadingIcon={icons.add}>
            <b>Invite members</b>
          </Button>
        }
      >
        filters
      </Toolbar>,
    );
    expect(whole()).toBe(true);
    rerender(<Toolbar action="Invite members">filters</Toolbar>);
    expect(screen.getByText("Invite members")).toBeInTheDocument();
  });
});
