import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { createRef, forwardRef, useState } from "react";
import { LinkProvider, type LinkComponentProps } from "../../utils/link-provider.js";
import { Menu } from "../menu/menu.js";
import { icons } from "../../icons/vocabulary.js";
import { BrandWordmark, KAESO_SIDEBAR_VARIANTS, Sidebar, useSidebar } from "./sidebar.js";
import { SidebarMeter } from "./sidebar-meter.js";
import { SidebarFloatingContext } from "./sidebar-context.js";

function State() {
  const { collapsed } = useSidebar();
  return <span data-testid="state">{collapsed ? "collapsed" : "expanded"}</span>;
}

describe("Sidebar", () => {
  it("mirrors the head at the foot and lets the foot's last control give way first", () => {
    render(
      <Sidebar.Provider>
        <Sidebar aria-label="Console">
          <Sidebar.Footer data-testid="footer" />
        </Sidebar>
      </Sidebar.Provider>,
    );
    expect(screen.getByTestId("footer")).toHaveClass("mb-8", "min-h-52", "sidebar-foot");
  });
  it("draws a line above the foot only while the list scrolls under it, with as much room above the account as the top leaves", () => {
    render(
      <Sidebar.Provider>
        <Sidebar aria-label="Console">
          <Sidebar.Content data-testid="content" />
          <Sidebar.Footer data-testid="footer" />
        </Sidebar>
      </Sidebar.Provider>,
    );
    const content = screen.getByTestId("content");
    const footer = screen.getByTestId("footer");
    expect(footer).toHaveClass("data-rows-under:hairline-t-strong", "py-8");
    expect(footer).not.toHaveAttribute("data-rows-under");
    Object.defineProperty(content, "scrollHeight", { configurable: true, value: 900 });
    Object.defineProperty(content, "clientHeight", { configurable: true, value: 600 });
    fireEvent.scroll(content);
    expect(footer).toHaveAttribute("data-rows-under");
    content.scrollTop = 300;
    fireEvent.scroll(content);
    expect(footer).not.toHaveAttribute("data-rows-under");
  });
  it("draws the line under the top at the foot of the search, not under the switcher above it", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Console">
          <Sidebar.Brand
            lead={
              <Sidebar.Switcher avatar={null} label="Northwind Labs">
                {null}
              </Sidebar.Switcher>
            }
          >
            <Sidebar.CollapseToggle />
          </Sidebar.Brand>
          <Sidebar.Search label="Search" shortcut={["mod", "k"]} />
          <Sidebar.Content data-testid="content" />
          <Sidebar.Footer />
        </Sidebar>
      </Sidebar.Provider>,
    );
    const head = screen.getByRole("button", { name: "Northwind Labs" }).closest("nav > *")!;
    const top = screen.getByRole("button", { name: "Search" }).parentElement!;
    const content = screen.getByTestId("content");
    expect(top.nextElementSibling).toBe(content);
    expect(top).toHaveClass("pb-8", "data-rows-under:hairline-b-strong");
    expect(top).not.toHaveAttribute("data-rows-under");
    content.scrollTop = 120;
    fireEvent.scroll(content);
    expect(top).toHaveAttribute("data-rows-under");
    expect(head).not.toHaveAttribute("data-rows-under");
    content.scrollTop = 0;
    fireEvent.scroll(content);
    expect(top).not.toHaveAttribute("data-rows-under");
  });
  it("draws it under the filter in the settings, and under the head when nothing stands between it and the list", () => {
    const page = (filter: boolean) => (
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Settings">
          <Sidebar.Brand lead={<Sidebar.BackLink href="/">Back to app</Sidebar.BackLink>} />
          {filter && <Sidebar.Filter label="Search settings" value="" onChange={() => undefined} />}
          <Sidebar.Content data-testid="content" ref={(el) => void (el && (el.scrollTop = 80))} />
        </Sidebar>
      </Sidebar.Provider>
    );
    const { rerender } = render(page(true));
    const head = screen.getByRole("link", { name: "Back to app" }).closest("nav > *")!;
    const filter = screen.getByRole("searchbox", { name: "Search settings" }).closest("nav > *")!;
    fireEvent.scroll(screen.getByTestId("content"));
    expect(filter).toHaveAttribute("data-rows-under");
    expect(head).not.toHaveAttribute("data-rows-under");
    rerender(page(false));
    fireEvent.scroll(screen.getByTestId("content"));
    expect(head).toHaveAttribute("data-rows-under");
    expect(head).toHaveClass("data-rows-under:hairline-b-strong");
  });
  it("draws it under the search in the rail too", () => {
    render(
      <Sidebar.Provider shortcut={false} defaultRail>
        <Sidebar aria-label="Console">
          <Sidebar.Brand>
            <Sidebar.RailToggle />
          </Sidebar.Brand>
          <Sidebar.Search label="Search" shortcut={["mod", "k"]} />
          <Sidebar.Content data-testid="content" ref={(el) => void (el && (el.scrollTop = 80))} />
        </Sidebar>
      </Sidebar.Provider>,
    );
    fireEvent.scroll(screen.getByTestId("content"));
    const top = screen.getByRole("button", { name: "Search" }).closest("nav > *")!;
    expect(top).toHaveAttribute("data-rows-under");
    expect(top).toHaveClass("pb-8", "data-rows-under:hairline-b-strong");
    expect(screen.getByRole("button", { name: "Icons only" }).closest("nav > *")).not.toHaveAttribute("data-rows-under");
  });
  it("draws its lines as shadows inside the band, so a row never moves when one appears", () => {
    const css = readFileSync(join(__dirname, "../../styles/kaeso.css"), "utf8");
    for (const edge of ["hairline-b-strong", "hairline-t-strong"]) {
      const rule = css.slice(css.indexOf(`@utility ${edge} {`), css.indexOf("}", css.indexOf(`@utility ${edge} {`)));
      expect(rule).toMatch(/box-shadow: inset 0 -?1px 0 var\(--k-line\);/);
      expect(rule).not.toMatch(/border|margin|padding|height/);
    }
  });
  it("takes its lines away when it leaves", () => {
    const { rerender } = render(
      <Sidebar.Provider>
        <Sidebar aria-label="Console">
          <Sidebar.Search label="Search" />
          <Sidebar.Content data-testid="content" ref={(el) => void (el && (el.scrollTop = 80))} />
          <Sidebar.Footer data-testid="footer" />
        </Sidebar>
      </Sidebar.Provider>,
    );
    const content = screen.getByTestId("content");
    Object.defineProperty(content, "scrollHeight", { configurable: true, value: 900 });
    Object.defineProperty(content, "clientHeight", { configurable: true, value: 600 });
    fireEvent.scroll(content);
    const top = screen.getByRole("button", { name: "Search" }).parentElement!;
    expect(top).toHaveAttribute("data-rows-under");
    expect(screen.getByTestId("footer")).toHaveAttribute("data-rows-under");
    rerender(
      <Sidebar.Provider>
        <Sidebar aria-label="Console">
          <Sidebar.Search label="Search" />
          <Sidebar.Footer data-testid="footer" />
        </Sidebar>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("button", { name: "Search" }).parentElement).not.toHaveAttribute("data-rows-under");
    expect(screen.getByTestId("footer")).not.toHaveAttribute("data-rows-under");
  });
  it("drops the lines once a long list gives way to a short one, without waiting for a scroll", async () => {
    const rows = (count: number) => Array.from({ length: count }, (_, i) => <Sidebar.Group key={`${count}-${i}`}>{null}</Sidebar.Group>);
    const height = vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockImplementation(function (this: HTMLElement) {
      return this.dataset.testid === "content" ? this.children.length * 400 : 0;
    });
    const visible = vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(() => 600);
    const page = (count: number, top = 0) => (
      <Sidebar.Provider>
        <Sidebar aria-label="Console">
          <Sidebar.Header data-testid="head" />
          <Sidebar.Content data-testid="content" ref={(el) => void (el && (el.scrollTop = top))}>
            {rows(count)}
          </Sidebar.Content>
          <Sidebar.Footer data-testid="footer" />
        </Sidebar>
      </Sidebar.Provider>
    );
    try {
      const { rerender } = render(page(3));
      const head = screen.getByTestId("head");
      const footer = screen.getByTestId("footer");
      expect(footer).toHaveAttribute("data-rows-under");
      rerender(page(3, 200));
      fireEvent.scroll(screen.getByTestId("content"));
      expect(head).toHaveAttribute("data-rows-under");
      rerender(page(1, 0));
      await waitFor(() => expect(footer).not.toHaveAttribute("data-rows-under"));
      expect(head).not.toHaveAttribute("data-rows-under");
      rerender(page(4));
      await waitFor(() => expect(footer).toHaveAttribute("data-rows-under"));
    } finally {
      height.mockRestore();
      visible.mockRestore();
    }
  });
  it("[ collapses and expands the page's sidebar", () => {
    render(
      <Sidebar.Provider>
        <State />
      </Sidebar.Provider>,
    );
    fireEvent.keyDown(window, { key: "[" });
    expect(screen.getByTestId("state")).toHaveTextContent("collapsed");
    fireEvent.keyDown(window, { key: "[" });
    expect(screen.getByTestId("state")).toHaveTextContent("expanded");
  });
  it("ignores [ in fields and when the shortcut is off", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <State />
      </Sidebar.Provider>,
    );
    fireEvent.keyDown(window, { key: "[" });
    expect(screen.getByTestId("state")).toHaveTextContent("expanded");
  });
  it("puts the resize edge beside the column that clips while it animates, and drops it when collapsed", () => {
    render(
      <Sidebar.Provider>
        <Sidebar aria-label="Console">
          <Sidebar.Content />
        </Sidebar>
        <State />
      </Sidebar.Provider>,
    );
    const edge = screen.getByRole("separator", { name: "Resize sidebar; press Enter to collapse" });
    expect(edge.closest(".sidebar-motion")).toBeNull();
    expect(edge.closest("nav")).toBeNull();
    fireEvent.keyDown(edge, { key: "Enter" });
    expect(screen.getByTestId("state")).toHaveTextContent("collapsed");
    expect(screen.queryByRole("separator", { name: "Resize sidebar; press Enter to collapse" })).toBeNull();
  });
  it("clips the column while it animates without a scroll position of its own, so focusing a link inside never shifts the sidebar sideways", () => {
    const css = readFileSync(join(__dirname, "../../styles/kaeso.css"), "utf8");
    const motion = css.slice(css.indexOf("@utility sidebar-motion {"), css.indexOf("}", css.indexOf("@utility sidebar-motion {")));
    expect(motion).toContain("overflow: clip;");
    expect(motion).not.toMatch(/overflow: (hidden|auto|scroll)/);
    render(
      <Sidebar.Provider>
        <Sidebar aria-label="Console" />
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("navigation", { name: "Console" }).closest(".sidebar-motion")).not.toBeNull();
  });
  it("marks the current page", () => {
    render(
      <Sidebar.Provider>
        <Sidebar aria-label="Console" resizable={false}>
          <Sidebar.Content>
            <Sidebar.Group>
              <Sidebar.Item href="/logs" active>
                Request logs
              </Sidebar.Item>
              <Sidebar.Item href="/usage">Usage</Sidebar.Item>
            </Sidebar.Group>
          </Sidebar.Content>
        </Sidebar>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("link", { name: "Request logs" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("link", { name: "Usage" })).not.toHaveAttribute("aria-current");
  });
  it("opens the group that holds the current page from its first paint, whatever was remembered, and lets the person close it", () => {
    localStorage.setItem("kaeso:docs-test:group:api", "false");
    const groups = (here: string) => (
      <Sidebar.Provider storageKey="docs-test">
        <Sidebar aria-label="Docs" resizable={false}>
          <Sidebar.Content>
            <Sidebar.Group id="guides" label="Guides" defaultOpen={false} current={here === "guides"}>
              <Sidebar.Item href="/guides/keys">Keys</Sidebar.Item>
            </Sidebar.Group>
            <Sidebar.Group id="api" label="API" defaultOpen={false} current={here === "api"}>
              <Sidebar.Item href="/api/errors" active={here === "api"}>
                Errors
              </Sidebar.Item>
            </Sidebar.Group>
          </Sidebar.Content>
        </Sidebar>
      </Sidebar.Provider>
    );
    const { rerender } = render(groups("api"));
    const api = screen.getByRole("button", { name: "API" });
    expect(api).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("button", { name: "Guides" })).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(api);
    expect(api).toHaveAttribute("aria-expanded", "false");
    rerender(groups("guides"));
    expect(screen.getByRole("button", { name: "Guides" })).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("button", { name: "API" })).toHaveAttribute("aria-expanded", "false");
    rerender(groups("api"));
    expect(screen.getByRole("button", { name: "API" })).toHaveAttribute("aria-expanded", "true");
    localStorage.clear();
  });
  it("puts an action at the foot as a lone icon named by its label", async () => {
    const onClick = vi.fn();
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Console" resizable={false}>
          <Sidebar.Footer>
            <Sidebar.Action icon={icons.search} label="Search" shortcut={["mod", "k"]} onClick={onClick} />
          </Sidebar.Footer>
        </Sidebar>
      </Sidebar.Provider>,
    );
    const search = screen.getByRole("button", { name: "Search" });
    expect(search).not.toHaveTextContent("Search");
    fireEvent.click(search);
    expect(onClick).toHaveBeenCalledOnce();
  });
  it("shows the wordmark as the home link and keeps the circles", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Console" resizable={false}>
          <Sidebar.Brand href="/" label="Kaeso home">
            <Sidebar.CollapseToggle />
          </Sidebar.Brand>
        </Sidebar>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("link", { name: "Kaeso home" })).toHaveAttribute("href", "/");
    expect(screen.getByRole("button", { name: "Collapse sidebar" })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Kaeso home" })).toHaveClass("relative", "tap-target");
  });
  it("gives the wordmark's place to the switcher of the place the app is in", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Console" resizable={false}>
          <Sidebar.Brand
            lead={
              <Sidebar.Switcher avatar={null} label="Northwind Labs">
                <Menu.Item>Organization settings</Menu.Item>
              </Sidebar.Switcher>
            }
          />
          <Sidebar.Footer>
            <Sidebar.CollapseToggle />
          </Sidebar.Footer>
        </Sidebar>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("button", { name: "Northwind Labs" })).toBeInTheDocument();
    expect(screen.queryByRole("link", { name: "Kaeso" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Collapse sidebar" })).toBeInTheDocument();
  });
  it("opens the switcher's menu", async () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Console" resizable={false}>
          <Sidebar.Footer>
            <Sidebar.Switcher avatar={null} label="Northwind Labs">
              <Menu.Item>Organization settings</Menu.Item>
            </Sidebar.Switcher>
          </Sidebar.Footer>
        </Sidebar>
      </Sidebar.Provider>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Northwind Labs", description: "Switch or open settings" }));
    await waitFor(() => expect(screen.getByRole("menuitem", { name: "Organization settings" })).toBeInTheDocument());
  });
  it("opens the switcher's menu at least as wide as the switcher, so the two never leave a ragged edge", async () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Console" resizable={false}>
          <Sidebar.Brand
            lead={
              <Sidebar.Switcher avatar={null} label="Checkout assistant" caption="Northwind Labs" side="bottom">
                <Menu.Item>Support triage</Menu.Item>
              </Sidebar.Switcher>
            }
          />
        </Sidebar>
      </Sidebar.Provider>,
    );
    const button = screen.getByRole("button", { name: "Checkout assistant Northwind Labs" });
    expect(button).toHaveClass("h-44");
    fireEvent.click(button);
    const menu = await screen.findByRole("menu");
    expect(menu).toHaveClass("min-w-menu-anchor");
    expect(menu).not.toHaveClass("min-w-220");
    expect(button).toHaveClass("open:bg-fill-2");
  });
  it("shows a caption under the switcher's label in the caption's tone, and reads it with the label", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Console" resizable={false}>
          <Sidebar.Footer>
            <Sidebar.Switcher avatar={null} label="Northwind Labs" caption="Deletion on 20 Oct" captionTone="danger">
              <Menu.Item>Organization settings</Menu.Item>
            </Sidebar.Switcher>
          </Sidebar.Footer>
        </Sidebar>
      </Sidebar.Provider>,
    );
    const button = screen.getByRole("button", { name: "Northwind Labs Deletion on 20 Oct" });
    expect(button).toHaveAccessibleDescription("Switch or open settings");
    expect(button).toHaveTextContent("Northwind LabsDeletion on 20 Oct");
    expect(screen.getByText("Deletion on 20 Oct")).toHaveClass(KAESO_SIDEBAR_VARIANTS.caption.danger.classes);
  });
  it("is named by its label and caption and described by what opening it does, the caption in the secondary tone by default", () => {
    const { rerender } = render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Switcher avatar={null} label="Northwind Labs">
          <Menu.Item>Organization settings</Menu.Item>
        </Sidebar.Switcher>
      </Sidebar.Provider>,
    );
    const button = screen.getByRole("button", { name: "Northwind Labs" });
    expect(button).toHaveAccessibleDescription("Switch or open settings");
    expect(button).not.toHaveAttribute("aria-label");
    expect(button).toHaveTextContent("Northwind Labs");
    rerender(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Switcher avatar={null} label="Northwind Labs" caption="Trial ends on 2 Nov">
          <Menu.Item>Organization settings</Menu.Item>
        </Sidebar.Switcher>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("button", { name: "Northwind Labs Trial ends on 2 Nov" })).toHaveAccessibleDescription("Switch or open settings");
    expect(screen.getByText("Trial ends on 2 Nov")).toHaveClass(KAESO_SIDEBAR_VARIANTS.caption.secondary.classes);
  });
  it("keeps the label and the caption in its name in rail mode", () => {
    render(
      <Sidebar.Provider shortcut={false} defaultRail>
        <Sidebar.Switcher avatar={null} label="Northwind Labs" caption="Deletion on 20 Oct" captionTone="danger">
          <Menu.Item>Organization settings</Menu.Item>
        </Sidebar.Switcher>
      </Sidebar.Provider>,
    );
    const button = screen.getByRole("button", { name: "Northwind Labs Deletion on 20 Oct" });
    expect(button).toHaveAccessibleDescription("Switch or open settings");
    expect(screen.getByText("Deletion on 20 Oct")).toHaveClass("sr-only");
  });
  it("takes what opening the switcher does from aria-label, and is named by it while it has no label", () => {
    const { rerender } = render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Switcher avatar={null} label="Ada Okafor" aria-label="Account and sign out">
          <Menu.Item>Sign out</Menu.Item>
        </Sidebar.Switcher>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("button", { name: "Ada Okafor" })).toHaveAccessibleDescription("Account and sign out");
    rerender(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Switcher avatar={null} label="" aria-label="Account and sign out">
          <Menu.Item>Sign out</Menu.Item>
        </Sidebar.Switcher>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("button", { name: "Account and sign out" })).not.toHaveAttribute("aria-describedby");
  });
  it("heads the items with the place, which opens its menu below", async () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Console" resizable={false}>
          <Sidebar.Content>
            <Sidebar.BackLink href="/orgs/northwind">Northwind Labs</Sidebar.BackLink>
            <Sidebar.Place avatar={<span data-testid="picture" />} label="Checkout assistant" aria-label="Switch project">
              <Menu.RadioGroup value="checkout">
                <Menu.RadioItem value="checkout" leading={<span data-testid="menu-picture" />} hint="Default">
                  Checkout assistant
                </Menu.RadioItem>
                <Menu.RadioItem value="fraud">Fraud screening</Menu.RadioItem>
              </Menu.RadioGroup>
            </Sidebar.Place>
            <Sidebar.Group>
              <Sidebar.Item href="/keys">API keys</Sidebar.Item>
            </Sidebar.Group>
          </Sidebar.Content>
        </Sidebar>
      </Sidebar.Provider>,
    );
    const place = screen.getByRole("button", { name: "Checkout assistant", description: "Switch project" });
    expect(place).toHaveClass("h-32", "px-8", "gap-8", "font-medium", "text-body-lg", "text-fg");
    expect(screen.getByTestId("picture").parentElement).toHaveClass("size-20");
    expect(place.querySelector("svg")).not.toBeNull();
    expect(screen.getByRole("link", { name: "Northwind Labs" })).toHaveClass("h-32", "px-8", "gap-8");
    fireEvent.click(place);
    await waitFor(() => expect(screen.getByRole("menuitemradio", { name: /Checkout assistant/ })).toHaveAttribute("aria-checked", "true"));
    expect(screen.getByTestId("menu-picture").parentElement).toHaveClass("size-16");
  });
  it("shows a place without a menu as a link, and in the rail as its picture", () => {
    render(
      <Sidebar.Provider shortcut={false} defaultRail>
        <Sidebar aria-label="Console" resizable={false}>
          <Sidebar.Content>
            <Sidebar.Place avatar={null} label="Checkout assistant" href="/projects/checkout" />
          </Sidebar.Content>
        </Sidebar>
      </Sidebar.Provider>,
    );
    const link = screen.getByRole("link", { name: "Checkout assistant" });
    expect(link).toHaveAttribute("href", "/projects/checkout");
    expect(link).toHaveClass("justify-center", "px-0");
  });
  it("routes menu links through LinkProvider", async () => {
    const RouterLink = forwardRef<HTMLAnchorElement, LinkComponentProps>(function RouterLink(props, ref) {
      return <a ref={ref} data-router="yes" {...props} />;
    });
    render(
      <LinkProvider component={RouterLink}>
        <Menu defaultOpen>
          <Menu.Trigger>
            <button type="button">Open</button>
          </Menu.Trigger>
          <Menu.Content>
            <Menu.LinkItem href="/settings">Settings</Menu.LinkItem>
            <Menu.LinkItem href="https://ui.kaeso.app" external>
              Documentation
            </Menu.LinkItem>
          </Menu.Content>
        </Menu>
      </LinkProvider>,
    );
    await waitFor(() => expect(screen.getByRole("menuitem", { name: "Settings" })).toHaveAttribute("data-router", "yes"));
    expect(screen.getByRole("menuitem", { name: /Documentation/ })).not.toHaveAttribute("data-router");
  });
});

describe("Sidebar part refs", () => {
  it("reach the wordmark's link, or the wordmark itself without a link", () => {
    const ref = createRef<HTMLAnchorElement | SVGSVGElement>();
    const { unmount } = render(<BrandWordmark ref={ref} href="/" label="Kaeso home" />);
    expect(ref.current).toBe(screen.getByRole("link", { name: "Kaeso home" }));
    unmount();
    render(<BrandWordmark ref={ref} label="Kaeso" />);
    expect(ref.current).toBe(screen.getByRole("img", { name: "Kaeso" }));
    expect(ref.current?.tagName.toLowerCase()).toBe("svg");
  });
  it("reach the switcher's button, which still opens its menu", async () => {
    const ref = createRef<HTMLButtonElement>();
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Switcher ref={ref} avatar={null} label="Northwind Labs">
          <Menu.Item>Organization settings</Menu.Item>
        </Sidebar.Switcher>
      </Sidebar.Provider>,
    );
    const button = screen.getByRole("button", { name: "Northwind Labs" });
    expect(ref.current).toBe(button);
    fireEvent.click(button);
    await waitFor(() => expect(screen.getByRole("menuitem", { name: "Organization settings" })).toBeInTheDocument());
    expect(ref.current).toBe(button);
  });
  it("reach the place's button, link or row", () => {
    const ref = createRef<HTMLElement>();
    const place = (props: { href?: string; children?: React.ReactNode }) => (
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Place ref={ref} avatar={null} label="Checkout assistant" aria-label="Switch project" {...props} />
      </Sidebar.Provider>
    );
    const { rerender } = render(place({ children: <Menu.Item>Fraud screening</Menu.Item> }));
    expect(ref.current).toBe(screen.getByRole("button", { name: "Checkout assistant" }));
    rerender(place({ href: "/projects/checkout" }));
    expect(ref.current).toBe(screen.getByRole("link", { name: "Checkout assistant" }));
    rerender(place({}));
    expect(ref.current?.tagName).toBe("DIV");
    expect(ref.current).toHaveTextContent("Checkout assistant");
  });
  it("reach the loading rows and both toggles", () => {
    const loading = createRef<HTMLDivElement>();
    const collapse = createRef<HTMLButtonElement>();
    const rail = createRef<HTMLButtonElement>();
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Loading ref={loading} rows={2} />
        <Sidebar.CollapseToggle ref={collapse} />
        <Sidebar.RailToggle ref={rail} />
      </Sidebar.Provider>,
    );
    expect(loading.current).toHaveAttribute("aria-busy", "true");
    expect(loading.current?.children).toHaveLength(2);
    expect(collapse.current).toBe(screen.getByRole("button", { name: "Collapse sidebar", expanded: true }));
    expect(rail.current).toBe(screen.getByRole("button", { name: "Icons only", pressed: false }));
  });

  it("marks its switcher as one with a chevron and puts search in a row like the items under it, with its shortcut", () => {
    const onClick = vi.fn();
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Switcher avatar={null} label="Northwind Labs">
          <Menu.Item>Organization settings</Menu.Item>
        </Sidebar.Switcher>
        <Sidebar.Search label="Search" shortcut={["mod", "k"]} onClick={onClick} />
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("button", { name: "Northwind Labs" }).querySelector("svg")).toBeInTheDocument();
    const search = screen.getByRole("button", { name: "Search" });
    expect(search).toHaveClass("w-full", "h-32", "pl-10", "gap-10", "bg-fill-1", "shadow-ring", "hover:bg-fill-2");
    expect(search).not.toHaveClass("bg-fill-2");
    expect(search).toHaveTextContent(/Search.*K$/);
    fireEvent.click(search);
    expect(onClick).toHaveBeenCalledOnce();
  });
});

describe("Sidebar head and links", () => {
  it("sets the head's picture in the items' icon column, with its text where theirs starts", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Switcher avatar={<span data-testid="head" />} label="Search ranking" caption="Northwind Labs">
          <Menu.Item>Project settings</Menu.Item>
        </Sidebar.Switcher>
        <Sidebar.Item icon={icons.overview} href="/">
          Overview
        </Sidebar.Item>
      </Sidebar.Provider>,
    );
    const head = screen.getByRole("button", { name: "Search ranking Northwind Labs" });
    const item = screen.getByRole("link", { name: "Overview" });
    expect(head).toHaveClass("pl-6", "gap-8", "h-44");
    expect(item).toHaveClass("px-8", "gap-8");
    expect(screen.getByTestId("head").parentElement).toHaveClass("size-24");
  });

  it("centres the head's picture in the rail", () => {
    render(
      <Sidebar.Provider shortcut={false} defaultRail>
        <Sidebar.Switcher avatar={<span />} label="Search ranking">
          <Menu.Item>Project settings</Menu.Item>
        </Sidebar.Switcher>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("button", { name: "Search ranking" })).toHaveClass("justify-center", "px-0");
  });

  it("stacks the head's switcher over the row's buttons in the rail, so neither covers the other", () => {
    const ref = createRef<HTMLDivElement>();
    render(
      <Sidebar.Provider shortcut={false} defaultRail>
        <Sidebar aria-label="Main" resizable={false}>
          <Sidebar.Brand ref={ref} lead={<span>Northwind Labs</span>}>
            <Sidebar.RailToggle />
          </Sidebar.Brand>
        </Sidebar>
      </Sidebar.Provider>,
    );
    expect(ref.current).toHaveClass("flex-col", "h-auto");
  });

  it("goes up a level from a row the size of the items, its arrow in their icon column, named by a tooltip in the rail", () => {
    const { unmount } = render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.BackLink href="/orgs/northwind/projects">All projects</Sidebar.BackLink>
        <Sidebar.Group>
          <Sidebar.Item icon={icons.overview} href="/orgs/northwind">
            Overview
          </Sidebar.Item>
        </Sidebar.Group>
      </Sidebar.Provider>,
    );
    const link = screen.getByRole("link", { name: "All projects" });
    const item = screen.getByRole("link", { name: "Overview" });
    for (const shared of ["h-32", "px-8", "gap-8", "text-body-lg", "text-fg-secondary", "hover:bg-fill-2", "press-scale"]) {
      expect(link).toHaveClass(shared);
      expect(item).toHaveClass(shared);
    }
    expect(link.querySelector("svg")?.parentElement).toHaveClass("size-20");
    expect(item.querySelector("svg")?.parentElement).toHaveClass("size-20");
    unmount();
    render(
      <Sidebar.Provider shortcut={false} defaultRail>
        <Sidebar.BackLink href="/orgs/northwind/projects">All projects</Sidebar.BackLink>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("link", { name: "All projects" })).toHaveClass("justify-center");
    expect(screen.getByText("All projects")).toHaveClass("sr-only");
  });

  it("filters the sidebar from a field in the search row's place, cleared by its button or Escape", () => {
    const onKeyDown = vi.fn();
    function Filter() {
      const [query, setQuery] = useState("");
      return (
        <Sidebar.Filter label="Search settings" value={query} onChange={(e) => setQuery(e.target.value)} onClear={() => setQuery("")} onKeyDown={onKeyDown} />
      );
    }
    render(
      <Sidebar.Provider shortcut={false}>
        <Filter />
      </Sidebar.Provider>,
    );
    const field = screen.getByRole("searchbox", { name: "Search settings" });
    expect(field).toHaveAttribute("placeholder", "Search settings");
    expect(screen.queryByRole("button", { name: "Clear search" })).toBeNull();
    fireEvent.change(field, { target: { value: "key" } });
    fireEvent.click(screen.getByRole("button", { name: "Clear search" }));
    expect(field).toHaveValue("");
    expect(field).toHaveFocus();
    fireEvent.change(field, { target: { value: "key" } });
    fireEvent.keyDown(field, { key: "Escape" });
    expect(field).toHaveValue("");
    fireEvent.keyDown(field, { key: "Enter" });
    expect(onKeyDown).toHaveBeenCalledTimes(2);
  });

  it("leaves the filter out of the rail, which has no room to type", () => {
    render(
      <Sidebar.Provider shortcut={false} defaultRail>
        <Sidebar.Filter label="Search settings" value="" onChange={() => undefined} />
      </Sidebar.Provider>,
    );
    expect(screen.queryByRole("searchbox")).toBeNull();
  });
});

describe("Sidebar redesign parts", () => {
  it("gives every destination one row: 32px, a 20px icon box, the current one filled across its width in medium", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Group>
          <Sidebar.Item icon={icons.overview} href="/" active>
            Overview
          </Sidebar.Item>
          <Sidebar.Item icon={icons.usage} href="/analytics">
            Analytics
          </Sidebar.Item>
        </Sidebar.Group>
      </Sidebar.Provider>,
    );
    const overview = screen.getByRole("link", { name: "Overview" });
    const analytics = screen.getByRole("link", { name: "Analytics" });
    expect(overview).toHaveAttribute("aria-current", "page");
    for (const row of [overview, analytics]) expect(row).toHaveClass("h-32", "w-full", "px-8", "gap-8", "rounded-sidebar", "text-body-lg", "press-scale");
    expect(overview).toHaveClass("bg-fill-3", "font-medium", "text-fg");
    expect(overview).not.toHaveClass("rounded-pill");
    expect(analytics).toHaveClass("text-fg-secondary", "hover:bg-fill-2");
    expect(analytics).not.toHaveClass("font-medium");
    expect(overview.querySelector("svg")?.parentElement).toHaveClass("size-20");
  });

  it("makes each row a centred 40px square in the rail, its name kept for screen readers", () => {
    render(
      <Sidebar.Provider shortcut={false} defaultRail>
        <Sidebar.Group>
          <Sidebar.Item icon={icons.overview} href="/" active>
            Overview
          </Sidebar.Item>
        </Sidebar.Group>
      </Sidebar.Provider>,
    );
    const link = screen.getByRole("link", { name: "Overview" });
    expect(link).toHaveClass("size-40", "mx-auto", "justify-center", "rounded-sidebar", "bg-fill-3");
    expect(screen.getByText("Overview")).toHaveClass("sr-only");
  });

  it("sets a tag beside the label in a soft pill, and a quiet closing row on the labels' line", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Group>
          <Sidebar.Item icon={icons.update} href="/updates" tag="New">
            Updates
          </Sidebar.Item>
          <Sidebar.Item href="/projects" quiet>
            View all
          </Sidebar.Item>
        </Sidebar.Group>
      </Sidebar.Provider>,
    );
    expect(screen.getByText("New")).toHaveClass("rounded-pill", "bg-fill-2", "text-caption");
    expect(screen.getByRole("link", { name: "Updates New" })).toBeInTheDocument();
    const all = screen.getByRole("link", { name: "View all" });
    expect(all).toHaveClass("text-fg-tertiary");
    expect(all.firstElementChild).toHaveClass("size-20");
  });

  it("sets a count right-aligned in tabular figures", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Item icon={icons.project} href="/projects" count={5}>
          Projects
        </Sidebar.Item>
      </Sidebar.Provider>,
    );
    expect(screen.getByText("5")).toHaveClass("tabular", "text-right", "text-fg-tertiary");
  });

  it("opens an outside page in a new tab, says so to screen readers and marks it with an arrow", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Item icon={icons.documentation} href="https://docs.example.com" external>
          Documentation
        </Sidebar.Item>
      </Sidebar.Provider>,
    );
    const link = screen.getByRole("link", { name: "Documentation (opens in a new tab)" });
    expect(link).toHaveAttribute("target", "_blank");
    expect(link).toHaveAttribute("rel", "noopener noreferrer");
    expect(link.querySelectorAll("svg")).toHaveLength(2);
  });

  it("shows usage as one full-radius hairline pill: a ring, what it measures, the share and a chevron, spoken with the amounts", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <SidebarMeter value={0.36} label="December budget" valueLabel="36%" valueText="36%, $32.40 of $90.00" href="/limits" />
      </Sidebar.Provider>,
    );
    const link = screen.getByRole("link", { name: "December budget 36%, $32.40 of $90.00" });
    expect(link).toHaveAttribute("href", "/limits");
    expect(link).toHaveClass("h-32", "shadow-ring", "rounded-pill", "pl-10");
    expect(link).not.toHaveClass("shadow-xs");
    expect(link.querySelectorAll("svg")).toHaveLength(2);
    expect(screen.getByText("36%")).toHaveAttribute("aria-hidden", "true");
    const arc = link.querySelectorAll("circle")[1]!;
    expect(arc).toHaveAttribute("stroke", "var(--k-viz-1)");
    expect(arc).toHaveAttribute("stroke-dasharray", "36 100");
  });

  it("turns the ring amber near the budget and red past it, and leaves it empty without use", () => {
    const { rerender, container } = render(
      <Sidebar.Provider shortcut={false}>
        <SidebarMeter value={0.86} label="December budget" valueLabel="86%" valueText="86%" />
      </Sidebar.Provider>,
    );
    expect(container.querySelectorAll("circle")[1]).toHaveAttribute("stroke", "var(--k-viz-2)");
    rerender(
      <Sidebar.Provider shortcut={false}>
        <SidebarMeter value={1.2} label="December budget" valueLabel="120%" valueText="120%" />
      </Sidebar.Provider>,
    );
    expect(container.querySelectorAll("circle")[1]).toHaveAttribute("stroke", "var(--k-danger)");
    expect(container.querySelectorAll("circle")[1]).toHaveAttribute("stroke-dasharray", "100 100");
    rerender(
      <Sidebar.Provider shortcut={false}>
        <SidebarMeter value={0} label="December budget" valueLabel="0%" valueText="0%" />
      </Sidebar.Provider>,
    );
    expect(container.querySelectorAll("circle")).toHaveLength(1);
  });

  it("keeps the meter's words for screen readers in the rail", () => {
    render(
      <Sidebar.Provider shortcut={false} defaultRail>
        <SidebarMeter value={0.36} label="December budget" valueLabel="36%" valueText="$32.40 of $90.00" href="/limits" />
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("link", { name: "December budget, $32.40 of $90.00" })).toHaveClass("justify-center");
  });

  it("closes the sidebar with the person in one row: avatar, name, the role after a dot, and the chevron", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Switcher variant="person" avatar={<span data-testid="avatar" />} label="Ada Okafor" caption="Owner">
          <Menu.Item>Sign out</Menu.Item>
        </Sidebar.Switcher>
      </Sidebar.Provider>,
    );
    const card = screen.getByRole("button", { name: "Ada Okafor · Owner", description: "Open the account menu" });
    expect(card).toHaveClass("h-40", "gap-8", "press-scale");
    expect(screen.getByTestId("avatar").parentElement).toHaveClass("size-24");
    expect(screen.getByText(/Owner/)).toHaveClass("text-fg-tertiary", "font-regular");
    expect(screen.getByText(/Owner/).parentElement).toHaveClass("truncate", "font-medium");
  });

  it("puts the head's own actions in 28px beside the place, and keeps them 32px in a rail", () => {
    const { unmount } = render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Main" resizable={false}>
          <Sidebar.Brand lead={<span>Northwind Labs</span>}>
            <Sidebar.Action icon={icons.search} label="Search" />
            <Sidebar.CollapseToggle />
          </Sidebar.Brand>
        </Sidebar>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("button", { name: "Search" })).toHaveClass("size-28");
    expect(screen.getByRole("button", { name: "Collapse sidebar" })).toHaveClass("size-28");
    unmount();
    render(
      <Sidebar.Provider shortcut={false} defaultRail>
        <Sidebar aria-label="Main" resizable={false}>
          <Sidebar.Brand lead={<span>Northwind Labs</span>}>
            <Sidebar.Action icon={icons.search} label="Search" />
          </Sidebar.Brand>
        </Sidebar>
      </Sidebar.Provider>,
    );
    const search = screen.getByRole("button", { name: "Search" });
    expect(search).toHaveClass("size-32");
    expect(search.parentElement?.parentElement).toHaveClass("flex-col");
  });

  it("scrolls as a whole in the phone's sheet, so the foot follows the list instead of covering it, and keeps the head in view", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <SidebarFloatingContext.Provider value>
          <Sidebar aria-label="Main">
            <Sidebar.Brand lead={<span>Northwind Labs</span>}>
              <Sidebar.CollapseToggle />
            </Sidebar.Brand>
            <Sidebar.Content data-testid="list" />
            <Sidebar.Footer layout="stack" data-testid="foot" />
          </Sidebar>
        </SidebarFloatingContext.Provider>
      </Sidebar.Provider>,
    );
    const nav = screen.getByRole("navigation", { name: "Main" });
    expect(nav).toHaveClass("overflow-y-auto", "touch-pan-y");
    expect(screen.getByTestId("list")).toHaveClass("flex-auto");
    expect(screen.getByTestId("list")).not.toHaveClass("overflow-y-auto", "min-h-0");
    expect(screen.getByText("Northwind Labs").closest("nav > *")).toHaveClass("sticky", "top-0", "bg-panel");
  });

  it("scrolls only its list beside the page, with the foot pinned under it", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Main">
          <Sidebar.Content data-testid="list" />
        </Sidebar>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("navigation", { name: "Main" })).not.toHaveClass("overflow-y-auto");
    expect(screen.getByTestId("list")).toHaveClass("min-h-0", "flex-1", "overflow-y-auto");
    expect(screen.getByTestId("list")).toHaveAttribute("data-sidebar-list");
  });

  it("stacks the foot's bands when asked, and keeps the row of controls by default", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Main" resizable={false}>
          <Sidebar.Footer data-testid="row" />
          <Sidebar.Footer data-testid="stack" layout="stack" />
        </Sidebar>
      </Sidebar.Provider>,
    );
    expect(screen.getByTestId("row")).toHaveClass("min-h-52", "items-center", "sidebar-foot");
    expect(screen.getByTestId("stack")).toHaveClass("flex-col", "items-stretch");
    expect(screen.getByTestId("stack")).not.toHaveClass("sidebar-foot");
  });

  it("labels groups in sentence case at the items' text size, never as small capitals", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Group label="Administration" collapsible={false}>
          <Sidebar.Item href="/members">Members</Sidebar.Item>
        </Sidebar.Group>
      </Sidebar.Provider>,
    );
    const label = screen.getByText("Administration").parentElement!;
    expect(label).toHaveClass("text-small", "text-fg-tertiary", "px-8");
    expect(label).not.toHaveClass("uppercase");
    expect(screen.getByRole("group", { name: "Administration" })).toBeInTheDocument();
  });
});

describe("Sidebar sections", () => {
  it("folds from a label with its chevron after the words, says so, remembers it, and grows its rows with fold-motion", async () => {
    localStorage.clear();
    const { unmount } = render(
      <Sidebar.Provider shortcut={false} storageKey="fold-test">
        <Sidebar.Group label="Gateway" id="gateway" action={<button type="button">Filter</button>}>
          <Sidebar.Item href="/keys">API keys</Sidebar.Item>
        </Sidebar.Group>
      </Sidebar.Provider>,
    );
    const fold = screen.getByRole("button", { name: "Gateway" });
    expect(fold).toHaveAttribute("aria-expanded", "true");
    expect(fold).toHaveClass("text-small", "text-fg-tertiary", "px-8");
    expect(fold.lastElementChild?.tagName.toLowerCase()).toBe("svg");
    expect(fold.parentElement).toContainElement(screen.getByRole("button", { name: "Filter" }));
    expect(screen.getByRole("link", { name: "API keys" }).closest(".fold-motion")).not.toBeNull();
    expect(screen.getByRole("group", { name: "Gateway" })).toContainElement(screen.getByRole("link", { name: "API keys" }));
    fireEvent.click(fold);
    expect(fold).toHaveAttribute("aria-expanded", "false");
    expect(localStorage.getItem("kaeso:fold-test:group:gateway")).toBe("false");
    unmount();
    render(
      <Sidebar.Provider shortcut={false} storageKey="fold-test">
        <Sidebar.Group label="Gateway" id="gateway">
          <Sidebar.Item href="/keys">API keys</Sidebar.Item>
        </Sidebar.Group>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("button", { name: "Gateway" })).toHaveAttribute("aria-expanded", "false");
    localStorage.clear();
  });

  it("keeps the person and one action in one foot row, stacked in the rail", () => {
    const { unmount } = render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.FootRow>
          <span>Ada Okafor</span>
          <Sidebar.Action icon={icons.documentation} label="Documentation" href="https://docs.example.com" external />
        </Sidebar.FootRow>
      </Sidebar.Provider>,
    );
    const docs = screen.getByRole("link", { name: "Documentation (opens in a new tab)" });
    expect(docs).toHaveAttribute("target", "_blank");
    expect(docs.parentElement).toHaveClass("flex", "items-center");
    expect(docs.parentElement).not.toHaveClass("flex-col-reverse");
    unmount();
    render(
      <Sidebar.Provider shortcut={false} defaultRail>
        <Sidebar.FootRow>
          <span>Ada Okafor</span>
        </Sidebar.FootRow>
      </Sidebar.Provider>,
    );
    expect(screen.getByText("Ada Okafor").parentElement).toHaveClass("flex-col-reverse");
  });
});
