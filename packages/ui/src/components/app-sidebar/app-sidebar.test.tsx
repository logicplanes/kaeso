import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { createRef, useState } from "react";
import { Menu } from "../menu/menu.js";
import { icons } from "../../icons/vocabulary.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { AppFrame } from "../app-frame/app-frame.js";
import { PageHeader } from "../page-header/page-header.js";
import { Sidebar } from "../sidebar/sidebar.js";
import { useSidebar } from "../sidebar/sidebar-state.js";
import { SidebarFloatingContext, SidebarSheetContext } from "../sidebar/sidebar-context.js";
import { AppSidebar } from "./app-sidebar.js";
import { AppSidebarMeter } from "./app-sidebar-meter.js";

await import("../tooltip/tooltip-root.js");

afterEach(() => localStorage.clear());

function State() {
  const { collapsed, railed, width } = useSidebar();
  return <output>{`${collapsed ? "collapsed" : "expanded"} ${railed ? "rail" : "plain"} ${width}`}</output>;
}

const rail = (extra?: React.ReactNode) => (
  <AppSidebar.Rail
    aria-label="Areas"
    head={
      <AppSidebar.RailSwitcher avatar={<span data-testid="org" />} label="Northwind Labs">
        <Menu.Item>Organization settings</Menu.Item>
      </AppSidebar.RailSwitcher>
    }
    foot={<AppSidebar.RailItem icon={icons.documentation} label="Documentation" href="https://docs.example.com" external />}
  >
    <AppSidebar.RailItem icon={icons.home} label="Home" href="/" active />
    <AppSidebar.RailItem icon={icons.search} label="Search" shortcut={["mod", "k"]} onClick={() => undefined} />
    <AppSidebar.RailItem icon={icons.settings} label="Settings" href="/settings" />
    {extra}
  </AppSidebar.Rail>
);

function Console({ storageKey }: { storageKey?: string }) {
  return (
    <Sidebar.Provider {...(storageKey ? { storageKey } : {})}>
      <AppSidebar aria-label="Console" rail={rail()}>
        <AppSidebar.Title>Northwind Labs</AppSidebar.Title>
        <AppSidebar.Content>
          <AppSidebar.Group>
            <AppSidebar.Item icon={icons.overview} href="/" active>
              Overview
            </AppSidebar.Item>
          </AppSidebar.Group>
        </AppSidebar.Content>
      </AppSidebar>
      <State />
    </Sidebar.Provider>
  );
}

const column = () => document.querySelector(".sidebar-motion")!;
const edge = () => screen.getByRole("separator", { name: "Resize sidebar; press Enter to collapse" });

describe("AppSidebar's two tiers", () => {
  it("sets a 48px rail beside a 248px panel, the column the width of both", () => {
    render(<Console />);
    expect(screen.getByRole("status")).toHaveTextContent("expanded rail 248");
    const nav = screen.getByRole("navigation", { name: "Console" });
    expect(nav.firstElementChild).toHaveAttribute("data-sidebar-rail");
    expect(nav.firstElementChild).toHaveClass("w-48", "hairline-r");
    expect(column()).toHaveStyle({ width: "296px" });
    expect(document.querySelector(".sidebar-panel")).toHaveStyle({ width: "248px" });
    expect(screen.getByRole("list", { name: "Areas" })).toHaveClass("gap-6", "pt-2");
  });

  it("hides only the panel from the current area's square, which says so, and keeps the rail", async () => {
    const user = userEvent.setup();
    render(<Console />);
    await act(() => lazyModulesSettled());
    const home = screen.getByRole("button", { name: "Home" });
    expect(home).toHaveAttribute("aria-current", "true");
    expect(home).toHaveAttribute("aria-expanded", "true");
    expect(home).toHaveClass("size-32", "rounded-sidebar", "bg-fill-3", "text-fg", "press-scale");
    await user.hover(home);
    await waitFor(() => expect(screen.getByRole("tooltip")).toHaveTextContent(/^Hide sidebar\[$/));
    await user.click(home);
    expect(home).toHaveAttribute("aria-expanded", "false");
    expect(screen.getByRole("status")).toHaveTextContent("collapsed rail");
    expect(column()).toHaveStyle({ width: "48px" });
    expect(column()).not.toHaveAttribute("data-collapsed");
    expect(document.querySelector("[data-panel-hidden]")).toHaveAttribute("aria-hidden", "true");
    expect(screen.queryByRole("link", { name: "Overview" })).toBeNull();
    expect(screen.queryByRole("separator")).toBeNull();
    await user.unhover(home);
    await user.hover(home);
    await waitFor(() => expect(screen.getByRole("tooltip")).toHaveTextContent(/^Show sidebar\[$/));
    fireEvent.keyDown(window, { key: "[" });
    expect(column()).toHaveStyle({ width: "296px" });
  });

  it("opens the other areas as links or actions, and the documentation in a new tab", () => {
    render(<Console />);
    const settings = screen.getByRole("link", { name: "Settings" });
    expect(settings).toHaveAttribute("href", "/settings");
    expect(settings).toHaveClass("text-fg-secondary", "hover:bg-fill-2");
    expect(settings).not.toHaveAttribute("aria-current");
    const docs = screen.getByRole("link", { name: "Documentation (opens in a new tab)" });
    expect(docs).toHaveAttribute("target", "_blank");
    expect(docs).toHaveClass("size-32");
  });

  it("walks the rail with the arrow keys, round from the last to the first", () => {
    render(<Console />);
    const org = screen.getByRole("button", { name: "Northwind Labs" });
    const home = screen.getByRole("button", { name: "Home" });
    home.focus();
    const key = (k: string) => fireEvent.keyDown(document.activeElement!, { key: k });
    key("ArrowUp");
    expect(org).toHaveFocus();
    home.focus();
    key("ArrowDown");
    expect(screen.getByRole("button", { name: "Search" })).toHaveFocus();
    key("ArrowDown");
    expect(screen.getByRole("link", { name: "Settings" })).toHaveFocus();
    key("ArrowDown");
    expect(screen.getByRole("link", { name: /Documentation/ })).toHaveFocus();
    key("ArrowDown");
    expect(org).toHaveFocus();
    screen.getByRole("link", { name: /Documentation/ }).focus();
    key("ArrowUp");
    expect(screen.getByRole("link", { name: "Settings" })).toHaveFocus();
    key("ArrowDown");
    fireEvent.keyDown(document.activeElement!, { key: "ArrowDown", altKey: true });
    expect(screen.getByRole("link", { name: /Documentation/ })).toHaveFocus();
  });

  it("puts the place in the rail as its picture in a 32px square, named with its caption, its menu beside it", async () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <AppSidebar.Rail
          head={
            <AppSidebar.RailSwitcher avatar={<span data-testid="avatar" />} label="Northwind Labs" caption="Deletion on 20 Oct" captionTone="danger">
              <Menu.Item>Organization settings</Menu.Item>
            </AppSidebar.RailSwitcher>
          }
          foot={
            <AppSidebar.RailSwitcher avatar={null} label="" at="bottom" aria-label="Account and sign out" data-force="hover">
              <Menu.Item>Sign out</Menu.Item>
            </AppSidebar.RailSwitcher>
          }
        />
      </Sidebar.Provider>,
    );
    const org = screen.getByRole("button", { name: "Northwind Labs Deletion on 20 Oct" });
    expect(org).toHaveAccessibleDescription("Switch or open settings");
    expect(org).toHaveClass("size-32", "justify-center");
    expect(screen.getByTestId("avatar").parentElement).toHaveClass("size-24");
    expect(org.querySelectorAll("svg")).toHaveLength(1);
    expect(screen.getByRole("button", { name: "Account and sign out" })).toHaveAttribute("data-force", "hover");
    fireEvent.click(org);
    expect(await screen.findByRole("menuitem", { name: "Organization settings" })).toBeInTheDocument();
  });
});

describe("AppSidebar's panel", () => {
  it("titles the panel with the area's name on the rail's line, and its 28px buttons: a quiet menu and the round one that creates", async () => {
    const onNew = vi.fn();
    render(
      <Sidebar.Provider shortcut={false}>
        <AppSidebar.Title
          actions={
            <>
              <AppSidebar.TitleButton icon={icons.more} label="Organization actions">
                <Menu.Item>Organization settings</Menu.Item>
              </AppSidebar.TitleButton>
              <AppSidebar.TitleButton icon={icons.add} label="New" filled onClick={onNew} data-force="hover" />
            </>
          }
        >
          Northwind Labs
        </AppSidebar.Title>
      </Sidebar.Provider>,
    );
    const name = screen.getByText("Northwind Labs");
    expect(name).toHaveClass("text-body-lg", "font-medium", "truncate", "pt-2");
    expect(name.parentElement).toHaveClass("mt-8", "h-52", "pl-20", "pr-12");
    const actions = screen.getByRole("button", { name: "Organization actions" });
    expect(actions).toHaveClass("size-28", "rounded-sidebar", "text-fg-secondary", "press-scale");
    const create = screen.getByRole("button", { name: "New" });
    expect(create).toHaveClass("size-28", "rounded-pill", "bg-fill-2", "shadow-ring");
    expect(create).toHaveAttribute("data-force", "hover");
    fireEvent.click(create);
    expect(onNew).toHaveBeenCalledOnce();
    fireEvent.click(actions);
    expect(await screen.findByRole("menuitem", { name: "Organization settings" })).toBeInTheDocument();
  });

  it("gives every destination one 28px row with its icon in a 20px box, the current one filled across its width in medium", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <AppSidebar.Group>
          <AppSidebar.Item icon={icons.overview} href="/" active>
            Overview
          </AppSidebar.Item>
          <AppSidebar.Item icon={icons.usage} href="/analytics" count={3} data-force="hover">
            Analytics
          </AppSidebar.Item>
          <AppSidebar.Item icon={icons.update} href="/updates" tag="New">
            Updates
          </AppSidebar.Item>
          <AppSidebar.Item href="/projects" quiet>
            All projects
          </AppSidebar.Item>
        </AppSidebar.Group>
      </Sidebar.Provider>,
    );
    const overview = screen.getByRole("link", { name: "Overview" });
    const analytics = screen.getByRole("link", { name: "Analytics 3" });
    expect(overview).toHaveAttribute("aria-current", "page");
    for (const row of [overview, analytics]) {
      expect(row).toHaveClass("h-28", "w-full", "px-6", "gap-4", "rounded-sidebar", "text-body");
      expect(row).not.toHaveClass("press-scale");
    }
    expect(overview).toHaveClass("bg-fill-3", "font-medium", "text-fg");
    expect(analytics).toHaveClass("text-fg-secondary", "hover:bg-fill-2");
    expect(analytics).toHaveAttribute("data-force", "hover");
    expect(overview.querySelector("svg")?.parentElement).toHaveClass("size-20");
    expect(screen.getByText("3")).toHaveClass("tabular", "text-right", "text-fg-tertiary");
    expect(screen.getByText("New")).toHaveClass("rounded-pill", "bg-fill-2", "text-caption");
    expect(screen.getByRole("link", { name: "All projects" })).toHaveClass("text-fg-tertiary");
  });

  it("folds a section from its muted name with the triangle after it, remembers it, and grows its rows with fold-motion", () => {
    const tree = () => (
      <Sidebar.Provider shortcut={false} storageKey="fold-test">
        <AppSidebar.Group label="Organization" id="organization">
          <AppSidebar.Item href="/providers">Providers</AppSidebar.Item>
        </AppSidebar.Group>
        <AppSidebar.Group label="Account" collapsible={false}>
          <AppSidebar.Item href="/profile">Profile</AppSidebar.Item>
        </AppSidebar.Group>
      </Sidebar.Provider>
    );
    const { unmount } = render(tree());
    const fold = screen.getByRole("button", { name: "Organization" });
    expect(fold).toHaveAttribute("aria-expanded", "true");
    expect(fold).toHaveClass("h-28", "px-8", "text-small", "text-fg-tertiary");
    expect(fold.lastElementChild?.tagName.toLowerCase()).toBe("svg");
    expect(screen.getByRole("group", { name: "Organization" })).toContainElement(screen.getByRole("link", { name: "Providers" }));
    expect(screen.getByRole("link", { name: "Providers" }).closest(".fold-motion")).not.toBeNull();
    expect(screen.getByRole("group", { name: "Account" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Account" })).toBeNull();
    fireEvent.click(fold);
    expect(fold).toHaveAttribute("aria-expanded", "false");
    expect(localStorage.getItem("kaeso:fold-test:group:organization")).toBe("false");
    unmount();
    render(tree());
    expect(screen.getByRole("button", { name: "Organization" })).toHaveAttribute("aria-expanded", "false");
  });

  it("holds rows in a branch one step in, folds it from the row, remembers it and opens it around the current page", () => {
    const tree = (current: boolean) => (
      <Sidebar.Provider shortcut={false} storageKey="tree-test">
        <AppSidebar.Content>
          <AppSidebar.Group label="Projects" id="projects">
            <AppSidebar.Branch id="project:checkout" label="Checkout assistant" leading={<span data-testid="tile" />} current={current} data-force="hover">
              <AppSidebar.Item icon={icons.requestLog} href="/logs" active={current}>
                Request logs
              </AppSidebar.Item>
              <AppSidebar.Branch id="project:checkout:more" icon={icons.more} label="More" flat>
                <AppSidebar.Item icon={icons.audit} href="/audit-log">
                  Audit log
                </AppSidebar.Item>
              </AppSidebar.Branch>
            </AppSidebar.Branch>
          </AppSidebar.Group>
        </AppSidebar.Content>
      </Sidebar.Provider>
    );
    const { unmount } = render(tree(false));
    const project = screen.getByRole("button", { name: "Checkout assistant" });
    expect(project).toHaveAttribute("aria-expanded", "false");
    expect(project).toHaveAttribute("data-force", "hover");
    expect(project).toHaveClass("h-28", "px-6", "gap-4", "text-fg-secondary");
    expect(screen.getByTestId("tile").parentElement).toHaveClass("size-20");
    expect(project.lastElementChild).toHaveClass("-rotate-90", "group-data-panel-open/fold:rotate-0");
    expect(screen.queryByRole("link", { name: "Request logs" })).toBeNull();
    fireEvent.click(project);
    expect(localStorage.getItem("kaeso:tree-test:group:project:checkout")).toBe("true");
    expect(screen.getByRole("link", { name: "Request logs" })).toHaveClass("pl-22");
    const more = screen.getByRole("button", { name: "More" });
    expect(more).toHaveClass("pl-22");
    fireEvent.click(more);
    expect(screen.getByRole("link", { name: "Audit log" })).toHaveClass("pl-22");
    fireEvent.click(project);
    unmount();
    const { unmount: again } = render(tree(false));
    expect(screen.getByRole("button", { name: "Checkout assistant" })).toHaveAttribute("aria-expanded", "false");
    again();
    render(tree(true));
    expect(screen.getByRole("button", { name: "Checkout assistant" })).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("link", { name: "Request logs" })).toHaveAttribute("aria-current", "page");
  });

  it("walks its rows as a tree: up and down through the rows in view, right opens or steps in, left folds or steps out", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <AppSidebar.Content>
          <AppSidebar.Group>
            <AppSidebar.Item href="/">Overview</AppSidebar.Item>
          </AppSidebar.Group>
          <AppSidebar.Group label="Projects">
            <AppSidebar.Branch label="Checkout assistant">
              <AppSidebar.Item href="/logs">Request logs</AppSidebar.Item>
            </AppSidebar.Branch>
          </AppSidebar.Group>
        </AppSidebar.Content>
      </Sidebar.Provider>,
    );
    const overview = screen.getByRole("link", { name: "Overview" });
    const section = screen.getByRole("button", { name: "Projects" });
    const project = screen.getByRole("button", { name: "Checkout assistant" });
    const key = (k: string) => fireEvent.keyDown(document.activeElement!, { key: k });
    overview.focus();
    key("ArrowDown");
    expect(section).toHaveFocus();
    key("ArrowDown");
    expect(project).toHaveFocus();
    key("ArrowDown");
    expect(project).toHaveFocus();
    key("ArrowRight");
    expect(project).toHaveAttribute("aria-expanded", "true");
    key("ArrowRight");
    expect(screen.getByRole("link", { name: "Request logs" })).toHaveFocus();
    key("ArrowLeft");
    expect(project).toHaveFocus();
    key("ArrowLeft");
    expect(project).toHaveAttribute("aria-expanded", "false");
    key("ArrowLeft");
    expect(section).toHaveFocus();
    key("ArrowLeft");
    expect(section).toHaveAttribute("aria-expanded", "false");
    key("End");
    expect(section).toHaveFocus();
    key("Home");
    expect(overview).toHaveFocus();
    key("ArrowUp");
    key("ArrowLeft");
    key("Tab");
    expect(overview).toHaveFocus();
    expect(fireEvent.keyDown(overview, { key: "ArrowDown", shiftKey: true })).toBe(true);
    expect(overview).toHaveFocus();
  });

  it("brings the current row into view when it becomes current", () => {
    const into = vi.fn();
    const original = Element.prototype.scrollIntoView;
    Element.prototype.scrollIntoView = into;
    const row = (active: boolean) => (
      <Sidebar.Provider shortcut={false}>
        <AppSidebar.Item href="/logs" active={active}>
          Request logs
        </AppSidebar.Item>
      </Sidebar.Provider>
    );
    const { rerender } = render(row(false));
    expect(into).not.toHaveBeenCalled();
    rerender(row(true));
    expect(into).toHaveBeenCalledWith({ block: "nearest" });
    Element.prototype.scrollIntoView = original;
  });

  it("acts from a row without a page and closes the phone's sheet after it", () => {
    const close = vi.fn();
    const onClick = vi.fn();
    render(
      <Sidebar.Provider shortcut={false}>
        <SidebarSheetContext.Provider value={{ peek: false, close }}>
          <AppSidebar.Item onClick={onClick}>Send feedback</AppSidebar.Item>
        </SidebarSheetContext.Provider>
      </Sidebar.Provider>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Send feedback" }));
    expect(onClick).toHaveBeenCalledOnce();
    expect(close).toHaveBeenCalledOnce();
  });

  it("draws a line under the title while rows go under it", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <AppSidebar aria-label="Console" rail={<AppSidebar.Rail />}>
          <AppSidebar.Title>Settings</AppSidebar.Title>
          <AppSidebar.Content data-testid="list" />
        </AppSidebar>
      </Sidebar.Provider>,
    );
    const title = screen.getByText("Settings").parentElement!;
    const list = screen.getByTestId("list");
    expect(title).toHaveClass("data-rows-under:hairline-b-strong");
    list.scrollTop = 40;
    fireEvent.scroll(list);
    expect(title).toHaveAttribute("data-rows-under");
    list.scrollTop = 0;
    fireEvent.scroll(list);
    expect(title).not.toHaveAttribute("data-rows-under");
  });

  it("filters the panel from a field under the title, cleared by its button or Escape", () => {
    const onKeyDown = vi.fn();
    function Filter() {
      const [query, setQuery] = useState("");
      return (
        <AppSidebar.Filter
          label="Search settings"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onClear={() => setQuery("")}
          onKeyDown={onKeyDown}
        />
      );
    }
    render(
      <Sidebar.Provider shortcut={false}>
        <Filter />
      </Sidebar.Provider>,
    );
    const field = screen.getByRole("searchbox", { name: "Search settings" });
    expect(screen.queryByRole("button", { name: "Clear search" })).toBeNull();
    fireEvent.change(field, { target: { value: "key" } });
    fireEvent.click(screen.getByRole("button", { name: "Clear search" }));
    expect(field).toHaveValue("");
    expect(field).toHaveFocus();
    fireEvent.change(field, { target: { value: "key" } });
    fireEvent.keyDown(field, { key: "Escape" });
    expect(field).toHaveValue("");
    expect(onKeyDown).toHaveBeenCalledOnce();
  });

  it("holds the panel's place with rows of its shape while it loads", () => {
    render(<AppSidebar.Loading rows={2} />);
    const status = screen.getByRole("status", { name: "Loading navigation" });
    expect(status).toHaveAttribute("aria-busy", "true");
    expect(status.children).toHaveLength(2);
    expect(status.firstElementChild).toHaveClass("h-28");
  });
});

describe("AppSidebar in the phone's sheet", () => {
  it("keeps the rail still while the panel beside it scrolls as a whole, its title in view, the current area a plain link", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <SidebarFloatingContext.Provider value>
          <AppSidebar aria-label="Main" rail={rail()}>
            <AppSidebar.Title>Northwind Labs</AppSidebar.Title>
            <AppSidebar.Content data-testid="list" />
          </AppSidebar>
        </SidebarFloatingContext.Provider>
      </Sidebar.Provider>,
    );
    const nav = screen.getByRole("navigation", { name: "Main" });
    const panel = screen.getByTestId("list").parentElement!;
    expect(nav).not.toHaveClass("overflow-y-auto");
    expect(nav.firstElementChild).toHaveAttribute("data-sidebar-rail");
    expect(panel).toHaveClass("overflow-y-auto", "touch-pan-y", "w-(--k-sidebar-width)");
    expect(screen.getByTestId("list")).toHaveClass("flex-auto");
    expect(screen.getByTestId("list")).not.toHaveClass("overflow-y-auto");
    expect(screen.getByText("Northwind Labs", { selector: "span.truncate" }).parentElement).toHaveClass("sticky", "top-0", "bg-panel");
    expect(screen.getByRole("link", { name: "Home" })).toHaveAttribute("aria-current", "true");
    expect(screen.queryByRole("separator")).toBeNull();
  });

  it("closes the sheet after an area that acts, such as search", () => {
    const close = vi.fn();
    const onSearch = vi.fn();
    render(
      <Sidebar.Provider shortcut={false}>
        <SidebarFloatingContext.Provider value>
          <SidebarSheetContext.Provider value={{ peek: false, close }}>
            <AppSidebar.Rail>
              <AppSidebar.RailItem icon={icons.search} label="Search" onClick={onSearch} />
            </AppSidebar.Rail>
          </SidebarSheetContext.Provider>
        </SidebarFloatingContext.Provider>
      </Sidebar.Provider>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Search" }));
    expect(onSearch).toHaveBeenCalledOnce();
    expect(close).toHaveBeenCalledOnce();
  });
});

describe("AppSidebar's motion and width", () => {
  let slides: { el: Element; frames: Keyframe[]; options: KeyframeAnimationOptions; finish: () => void }[] = [];
  beforeEach(() => {
    slides = [];
    Element.prototype.animate = function (this: Element, frames: Keyframe[], options: KeyframeAnimationOptions) {
      const animation = { finished: new Promise<void>(() => undefined), onfinish: null as null | (() => void), cancel: () => undefined };
      slides.push({ el: this, frames, options, finish: () => animation.onfinish?.() });
      return animation as unknown as Animation;
    } as typeof Element.prototype.animate;
    Element.prototype.getAnimations = () => [];
    vi.spyOn(window, "matchMedia").mockImplementation((query: string) => ({ matches: query.includes("min-width"), media: query }) as MediaQueryList);
  });
  afterEach(() => {
    delete (Element.prototype as Partial<Element>).animate;
    delete (Element.prototype as Partial<Element>).getAnimations;
    vi.restoreAllMocks();
  });

  it("slides the panel under the rail's edge and the page with it, the panel keeping its width while it moves", () => {
    render(
      <Sidebar.Provider>
        <AppFrame
          sidebar={
            <AppSidebar aria-label="Console" rail={rail()}>
              <AppSidebar.Content />
            </AppSidebar>
          }
        >
          <PageHeader start={<AppFrame.MenuButton />} title="Request logs" />
        </AppFrame>
      </Sidebar.Provider>,
    );
    const page = document.querySelector("[data-sidebar-follows]")!;
    const clip = document.querySelector<HTMLElement>(".sidebar-panel")!;
    const panel = clip.firstElementChild!;
    expect(document.querySelector("[data-sidebar-expand]")).not.toHaveClass("lg:inline-flex");
    fireEvent.click(screen.getByRole("button", { name: "Home" }), { detail: 1 });
    expect(column()).toHaveStyle({ width: "48px" });
    expect(clip.style.width).toBe("248px");
    const moves = (el: Element) => slides.filter((s) => s.el === el).map((s) => s.frames.map((f) => f.transform).join(" → "));
    expect(moves(page)).toEqual(["translateX(248px) → translateX(0)"]);
    expect(moves(panel)).toEqual(["translateX(0px) → translateX(-248px)"]);
    act(() => slides.at(-1)!.finish());
    expect(clip.style.width).toBe("0px");
    expect(column()).not.toHaveAttribute("data-sliding");
    expect(document.querySelector("[data-sidebar-expand]")).not.toHaveClass("lg:inline-flex");
  });

  it("switches at once from the keyboard and gives focus to the current area's square", async () => {
    render(<Console />);
    screen.getByRole("link", { name: "Overview" }).focus();
    fireEvent.keyDown(window, { key: "[" });
    expect(slides).toHaveLength(0);
    await waitFor(() => expect(screen.getByRole("button", { name: "Home" })).toHaveFocus());
  });

  it("resizes the panel from its edge, the column the panel and the rail, and a double-click sets it back", () => {
    render(<Console storageKey="app" />);
    fireEvent.pointerDown(edge(), { clientX: 296, pointerId: 1 });
    act(() => {
      edge().dispatchEvent(new PointerEvent("pointermove", { clientX: 320, pointerId: 1 }));
    });
    expect(column()).toHaveStyle({ width: "320px" });
    expect(document.querySelector(".sidebar-panel")).toHaveStyle({ width: "272px" });
    act(() => edge().dispatchEvent(new PointerEvent("pointerup", { pointerId: 1 })));
    expect(screen.getByRole("status")).toHaveTextContent("expanded rail 272");
    expect(localStorage.getItem("kaeso:app:width")).toBe("272");
    fireEvent.doubleClick(edge());
    expect(screen.getByRole("status")).toHaveTextContent("expanded rail 248");
    fireEvent.keyDown(edge(), { key: "End" });
    expect(edge()).toHaveAttribute("aria-valuenow", "280");
  });

  it("reaches the rail, its squares and the place, the title and its button, a row and a branch", () => {
    const refs = {
      nav: createRef<HTMLElement>(),
      rail: createRef<HTMLDivElement>(),
      area: createRef<HTMLElement>(),
      place: createRef<HTMLButtonElement>(),
      title: createRef<HTMLDivElement>(),
      button: createRef<HTMLButtonElement>(),
      group: createRef<HTMLDivElement>(),
      item: createRef<HTMLElement>(),
      branch: createRef<HTMLLIElement>(),
      filter: createRef<HTMLInputElement>(),
      content: createRef<HTMLDivElement>(),
      loading: createRef<HTMLDivElement>(),
    };
    render(
      <Sidebar.Provider shortcut={false}>
        <AppSidebar
          ref={refs.nav}
          aria-label="Console"
          rail={
            <AppSidebar.Rail
              ref={refs.rail}
              head={
                <AppSidebar.RailSwitcher ref={refs.place} avatar={null} label="Northwind Labs">
                  <Menu.Item>Organization settings</Menu.Item>
                </AppSidebar.RailSwitcher>
              }
            >
              <AppSidebar.RailItem ref={refs.area} icon={icons.settings} label="Settings" href="/settings" />
            </AppSidebar.Rail>
          }
        >
          <AppSidebar.Title ref={refs.title} actions={<AppSidebar.TitleButton ref={refs.button} icon={icons.add} label="New" />}>
            Northwind Labs
          </AppSidebar.Title>
          <AppSidebar.Filter ref={refs.filter} label="Search settings" />
          <AppSidebar.Content ref={refs.content}>
            <AppSidebar.Loading ref={refs.loading} />
            <AppSidebar.Group ref={refs.group}>
              <AppSidebar.Item ref={refs.item} href="/">
                Overview
              </AppSidebar.Item>
              <AppSidebar.Branch ref={refs.branch} label="Checkout assistant">
                <AppSidebar.Item href="/logs">Request logs</AppSidebar.Item>
              </AppSidebar.Branch>
            </AppSidebar.Group>
          </AppSidebar.Content>
        </AppSidebar>
      </Sidebar.Provider>,
    );
    expect(refs.nav.current).toBe(screen.getByRole("navigation", { name: "Console" }));
    expect(refs.rail.current).toHaveAttribute("data-sidebar-rail");
    expect(refs.area.current).toBe(screen.getByRole("link", { name: "Settings" }));
    expect(refs.place.current).toBe(screen.getByRole("button", { name: "Northwind Labs" }));
    expect(refs.title.current).toHaveTextContent("Northwind Labs");
    expect(refs.button.current).toBe(screen.getByRole("button", { name: "New" }));
    expect(refs.filter.current).toBe(screen.getByRole("searchbox"));
    expect(refs.content.current).toHaveAttribute("data-sidebar-list");
    expect(refs.loading.current).toHaveAttribute("aria-busy", "true");
    expect(refs.group.current).toContainElement(refs.item.current);
    expect(refs.branch.current).toContainElement(screen.getByRole("button", { name: "Checkout assistant" }));
  });
});

describe("AppSidebarMeter", () => {
  it("shows the share as a ring in a 32px circle, its words in the tooltip and for screen readers, and links where it leads", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <AppSidebarMeter value={0.36} label="December budget" valueLabel="36%" valueText="36%, $32.40 of $90.00" href="/limits" data-force="hover" />
      </Sidebar.Provider>,
    );
    const ring = screen.getByRole("link", { name: "December budget, 36%, $32.40 of $90.00" });
    expect(ring).toHaveAttribute("href", "/limits");
    expect(ring).toHaveAttribute("data-force", "hover");
    expect(ring).toHaveClass("size-32", "rounded-pill", "press-scale");
    const arc = ring.querySelectorAll("circle")[1]!;
    expect(arc).toHaveAttribute("stroke", "var(--k-viz-1)");
    expect(arc).toHaveAttribute("stroke-dasharray", "36 100");
  });

  it("turns amber near the budget and red past it, leaves the ring empty without use, and is no link without a page", () => {
    const { rerender, container } = render(<AppSidebarMeter value={0.86} label="December budget" valueLabel="86%" valueText="86%" />);
    expect(container.querySelectorAll("circle")[1]).toHaveAttribute("stroke", "var(--k-viz-2)");
    expect(screen.queryByRole("link")).toBeNull();
    rerender(<AppSidebarMeter value={1.2} label="December budget" valueLabel="120%" valueText="120%" />);
    expect(container.querySelectorAll("circle")[1]).toHaveAttribute("stroke", "var(--k-danger)");
    expect(container.querySelectorAll("circle")[1]).toHaveAttribute("stroke-dasharray", "100 100");
    rerender(<AppSidebarMeter value={Number.NaN} label="December budget" valueLabel="0%" valueText="0%" />);
    expect(container.querySelectorAll("circle")).toHaveLength(1);
  });
});
