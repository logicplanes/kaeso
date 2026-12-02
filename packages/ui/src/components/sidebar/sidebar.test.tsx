import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { createRef, forwardRef } from "react";
import { LinkProvider, type LinkComponentProps } from "../../utils/link-provider.js";
import { Menu } from "../menu/menu.js";
import { icons } from "../../icons/vocabulary.js";
import { BrandWordmark, KAESO_SIDEBAR_VARIANTS, Sidebar, useSidebar } from "./sidebar.js";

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
  it("draws a line above the foot only while the list scrolls under it", () => {
    render(
      <Sidebar.Provider>
        <Sidebar aria-label="Console">
          <Sidebar.Content data-testid="content" />
          <Sidebar.Footer data-testid="footer" />
        </Sidebar>
      </Sidebar.Provider>,
    );
    const content = screen.getByTestId("content");
    const root = screen.getByRole("navigation", { name: "Console" });
    expect(screen.getByTestId("footer")).toHaveClass("group-data-scrolled-under/sidebar:hairline-t-strong");
    expect(root).not.toHaveAttribute("data-scrolled-under");
    Object.defineProperty(content, "scrollHeight", { configurable: true, value: 900 });
    Object.defineProperty(content, "clientHeight", { configurable: true, value: 600 });
    fireEvent.scroll(content);
    expect(root).toHaveAttribute("data-scrolled-under");
    content.scrollTop = 300;
    fireEvent.scroll(content);
    expect(root).not.toHaveAttribute("data-scrolled-under");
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
    expect(place).toHaveClass("h-36", "px-16", "gap-8", "font-medium", "text-fg");
    expect(screen.getByTestId("picture").parentElement).toHaveClass("size-18");
    expect(screen.getByRole("link", { name: "Northwind Labs" })).toHaveClass("px-16", "gap-8");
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

  it("marks its switcher as one with a chevron and puts search in a full-width row with its shortcut", () => {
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
    expect(search).toHaveClass("w-full");
    expect(search).toHaveTextContent(/Search.*K$/);
    fireEvent.click(search);
    expect(onClick).toHaveBeenCalledOnce();
  });

  it("names the running version under the account as the wordmark and its number, which opens what's new, and leaves it out of the rail", () => {
    const onClick = vi.fn();
    const { unmount } = render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar.Footer>
          <span>Ada Okafor</span>
        </Sidebar.Footer>
        <Sidebar.Version version="3.1.0" label="What's new in Kaeso" onClick={onClick} />
      </Sidebar.Provider>,
    );
    const version = screen.getByRole("button", { name: "Kaeso 3.1.0" });
    expect(version).toHaveClass("text-caption", "text-fg-tertiary", "tap-target");
    expect(version.querySelector("svg")).toHaveAttribute("fill", "currentColor");
    fireEvent.click(version);
    expect(onClick).toHaveBeenCalledOnce();
    unmount();
    render(
      <Sidebar.Provider shortcut={false} defaultRail>
        <Sidebar.Version version="3.1.0" label="What's new in Kaeso" onClick={onClick} />
      </Sidebar.Provider>,
    );
    expect(screen.queryByRole("button", { name: "Kaeso 3.1.0" })).not.toBeInTheDocument();
  });
});
