import { readFileSync } from "node:fs";
import { join } from "node:path";
import { createRef, useLayoutEffect, useRef, type ReactNode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppFrame } from "./app-frame.js";
import { NavSheet } from "./nav-sheet.js";
import { PageHeader } from "../page-header/page-header.js";
import { Sidebar } from "../sidebar/sidebar.js";
import { Button } from "../button/button.js";
import { Banner } from "../banner/banner.js";
import { Menu } from "../menu/menu.js";
import { Dialog } from "../dialog/dialog.js";
import { icons } from "../../icons/vocabulary.js";
import { LocaleProvider, type UiMessages } from "../../i18n/index.js";
import de from "../../i18n/locales/de.js";
import zhCN from "../../i18n/locales/zh-CN.js";

function Page(props: { description?: string }) {
  return (
    <Sidebar.Provider shortcut={false}>
      <AppFrame.Settings title="Members" actions={<Button size="sm">Invite member</Button>} {...props}>
        <p>Rows</p>
      </AppFrame.Settings>
    </Sidebar.Provider>
  );
}

const css = readFileSync(join(__dirname, "../../styles/kaeso.css"), "utf8");
const settingsColumn = css.match(/@utility settings-column \{[\s\S]+?\n\}/)![0];

describe("AppFrame.Settings", () => {
  it("scrolls the page in its body, marked as the page's scroller", () => {
    render(<Page />);
    expect(screen.getByText("Rows").closest("[data-frame-body]")).toHaveClass("overflow-y-auto", "overscroll-contain");
  });

  it("puts the actions on the title's line and the description below both", () => {
    render(<Page description="People in the organization and their rights in it." />);
    const title = screen.getByRole("heading", { level: 1, name: "Members" });
    const actions = screen.getByRole("button", { name: "Invite member" }).parentElement!;
    const description = screen.getByText("People in the organization and their rights in it.");
    expect(title.compareDocumentPosition(actions) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(actions.compareDocumentPosition(description) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(description).toHaveClass("basis-full");
  });
  it("lets a long title take the room beside the actions instead of wrapping onto a line of its own above them", () => {
    render(<Page />);
    const title = screen.getByRole("heading", { level: 1, name: "Members" });
    expect(title).toHaveClass("sm:flex-1", "min-w-0");
    expect(title).not.toHaveClass("flex-1");
  });
  it("makes the actions' line no taller than the title's, so a header with actions is as tall as one without", () => {
    render(<Page description="People in the organization and their rights in it." />);
    const actions = screen.getByRole("button", { name: "Invite member" }).parentElement!;
    expect(actions).toHaveClass("min-h-32");
    expect(actions.className.split(" ")).not.toContain("h-34");
  });
  it("keeps the actions on the title's line without a description", () => {
    render(<Page />);
    const line = screen.getByRole("heading", { level: 1, name: "Members" }).parentElement!;
    expect(line).toContainElement(screen.getByRole("button", { name: "Invite member" }));
  });
  it("on a phone, keeps the actions beside the title and the description under both, and starts 16px under the bar", () => {
    render(<Page description="People in the organization and their rights in it." />);
    const actions = screen.getByRole("button", { name: "Invite member" }).parentElement!;
    expect(actions.previousElementSibling).toBe(screen.getByRole("heading", { level: 1 }));
    expect(actions.nextElementSibling).toHaveTextContent("People in the organization and their rights in it.");
    expect(actions).toHaveClass("shrink-0");
    expect(screen.getByRole("heading", { level: 1 }).closest("header")!.parentElement).toHaveClass("pt-16", "lg:pt-64");
  });
  it("without the sidebar, spans the panel on the phone bar's gutter, and beside it centres a column of its own", () => {
    render(<Page />);
    const column = screen.getByRole("heading", { level: 1 }).closest("header")!.parentElement!;
    expect(column).toHaveClass("w-full", "px-gutter", "settings-column");
    expect(settingsColumn).toContain("margin-inline: auto;");
    expect(settingsColumn).toMatch(/@variant lg \{\s*max-width: var\(--container-settings\);/);
  });
  it("widens its column where a section's heading fits beside its rows", () => {
    render(<Page />);
    const column = screen.getByRole("heading", { level: 1 }).closest("header")!.parentElement!;
    expect(column).toHaveClass("settings-column");
    expect(settingsColumn).toMatch(/@variant @settings-split \{\s*max-width: var\(--container-settings-wide\);/);
    expect(column.parentElement).toHaveClass("@container");
  });
});

function Shell({
  brandHref,
  wordmark,
  phoneLead,
  phoneActions,
  band,
  bandStart,
  rail = false,
}: {
  brandHref?: string;
  wordmark?: boolean;
  phoneLead?: ReactNode;
  phoneActions?: ReactNode;
  band?: ReactNode;
  bandStart?: number;
  rail?: boolean;
}) {
  return (
    <Sidebar.Provider shortcut={false} defaultRail={rail}>
      <AppFrame
        band={band}
        bandStart={bandStart}
        brandHref={brandHref}
        brandLabel="Kaeso home"
        wordmark={wordmark}
        phoneLead={phoneLead}
        phoneActions={phoneActions}
        sidebar={
          <Sidebar aria-label="Console">
            <Sidebar.Brand href="/" label="Kaeso home">
              <Sidebar.CollapseToggle />
            </Sidebar.Brand>
            <Sidebar.Content>
              <Sidebar.Group>
                <Sidebar.Item href="/logs">Request logs</Sidebar.Item>
              </Sidebar.Group>
            </Sidebar.Content>
          </Sidebar>
        }
      >
        <PageHeader start={<AppFrame.MenuButton />} title="Request logs" />
      </AppFrame>
    </Sidebar.Provider>
  );
}

function OrgSwitcher({ name }: { name: string }) {
  return (
    <Sidebar.Switcher avatar={null} label={name}>
      <Menu.Item>Southwind Retail</Menu.Item>
      <Menu.Item>Organization settings</Menu.Item>
    </Sidebar.Switcher>
  );
}

describe("AppFrame's phone bar", () => {
  beforeEach(() =>
    (window as unknown as { happyDOM: { setViewport: (v: { width: number; height: number }) => void } }).happyDOM.setViewport({ width: 390, height: 844 }),
  );
  it("puts the wordmark alone first and the navigation toggle after it", () => {
    render(<Shell brandHref="/" />);
    const bar = document.querySelector<HTMLElement>("[data-phone-bar]")!;
    expect(bar.tagName).toBe("HEADER");
    const link = within(bar).getByRole("link", { name: "Kaeso home" });
    const toggle = within(bar).getByRole("button", { name: "Open navigation" });
    expect(link.compareDocumentPosition(toggle) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(within(bar).getAllByRole("link")).toHaveLength(1);
    expect(within(bar).getAllByRole("button")).toHaveLength(1);
    expect(toggle).toHaveAttribute("aria-expanded", "false");
    expect(toggle).toHaveAttribute("aria-haspopup", "dialog");
    expect(bar.compareDocumentPosition(screen.getByRole("main")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("gives the wordmark a hit area a finger can reach", () => {
    render(<Shell brandHref="/" />);
    const bar = document.querySelector<HTMLElement>("[data-phone-bar]")!;
    expect(within(bar).getByRole("link", { name: "Kaeso home" })).toHaveClass("relative", "tap-target");
  });
  it("puts its own actions between the wordmark and the navigation toggle", async () => {
    let searched = 0;
    render(
      <Shell
        brandHref="/"
        phoneActions={<Button variant="ghost" size="sm" icon={icons.search} aria-label="Search" tooltip={false} onClick={() => (searched += 1)} />}
      />,
    );
    const bar = document.querySelector<HTMLElement>("[data-phone-bar]")!;
    expect(
      within(bar)
        .getAllByRole("button")
        .map((b) => b.getAttribute("aria-label")),
    ).toEqual(["Search", "Open navigation"]);
    await userEvent.click(within(bar).getByRole("button", { name: "Search" }));
    expect(searched).toBe(1);
    expect(within(bar).getByRole("button", { name: "Open navigation" })).toHaveAttribute("aria-expanded", "false");
  });
  it("shows the plain wordmark, named, without a home link", () => {
    render(<Shell />);
    const bar = document.querySelector<HTMLElement>("[data-phone-bar]")!;
    expect(within(bar).queryByRole("link")).toBeNull();
    expect(within(bar).getByRole("img", { name: "Kaeso home" })).toBeInTheDocument();
  });
  it("leaves the wordmark out when asked, with its actions and the navigation toggle still at its end", () => {
    render(
      <Shell brandHref="/" wordmark={false} phoneActions={<Button variant="ghost" size="sm" icon={icons.search} aria-label="Search" tooltip={false} />} />,
    );
    const bar = document.querySelector<HTMLElement>("[data-phone-bar]")!;
    expect(within(bar).queryByRole("link")).not.toBeInTheDocument();
    expect(within(bar).queryByRole("img")).not.toBeInTheDocument();
    const row = bar.firstElementChild!;
    expect(row).toHaveClass("justify-end");
    expect(row.children).toHaveLength(1);
    expect(
      within(bar)
        .getAllByRole("button")
        .map((b) => b.getAttribute("aria-label")),
    ).toEqual(["Search", "Open navigation"]);
  });
  it("puts the place's switcher first, in the wordmark's place, with its actions and the navigation toggle at the end", () => {
    render(
      <Shell
        brandHref="/"
        wordmark={false}
        phoneLead={<OrgSwitcher name="Northwind Labs" />}
        phoneActions={<Button variant="ghost" size="sm" icon={icons.search} aria-label="Search" tooltip={false} />}
      />,
    );
    const bar = document.querySelector<HTMLElement>("[data-phone-bar]")!;
    expect(within(bar).queryByRole("link")).not.toBeInTheDocument();
    expect(
      within(bar)
        .getAllByRole("button")
        .map((b) => b.textContent || b.getAttribute("aria-label")),
    ).toEqual(["Northwind Labs", "Search", "Open navigation"]);
    const row = bar.firstElementChild!;
    expect(row).toHaveClass("justify-between", "gap-8");
    const [lead, end] = [...row.children];
    expect(lead).toHaveClass("flex", "min-w-0", "flex-1");
    expect(end).toHaveClass("shrink-0");
  });
  it("gives the lead the wordmark's place even where the wordmark stays on", () => {
    render(<Shell brandHref="/" phoneLead={<OrgSwitcher name="Northwind Labs" />} />);
    const bar = document.querySelector<HTMLElement>("[data-phone-bar]")!;
    expect(within(bar).queryByRole("link", { name: "Kaeso home" })).not.toBeInTheDocument();
    expect(within(bar).queryByRole("img", { name: "Kaeso home" })).not.toBeInTheDocument();
    expect(within(bar).getByRole("button", { name: "Northwind Labs" })).toBeInTheDocument();
  });
  it("fits the switcher to its name, starting on the gutter with its avatar 12px in, and ends a long name in an ellipsis", () => {
    const long = "Northwind Laboratories for Applied Research and Developments";
    expect(long).toHaveLength(60);
    render(<Shell wordmark={false} phoneLead={<OrgSwitcher name={long} />} />);
    const bar = document.querySelector<HTMLElement>("[data-phone-bar]")!;
    const button = within(bar).getByRole("button", { name: long });
    expect(button).toHaveClass("max-w-full", "min-w-0", "pl-12");
    expect(button).not.toHaveClass("w-full");
    expect(button).not.toHaveClass("pl-16");
    const name = within(button).getByText(long);
    expect(name).toHaveClass("min-w-0", "truncate");
    expect(name).not.toHaveClass("flex-1");
    expect(bar.firstElementChild).toHaveClass("px-gutter");
  });
  it("keeps the sidebar's own switcher full width, opening its menu to its own side", async () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <Sidebar aria-label="Console">
          <Sidebar.Brand lead={<OrgSwitcher name="Northwind Labs" />} wordmark={false} />
        </Sidebar>
      </Sidebar.Provider>,
    );
    const button = screen.getByRole("button", { name: "Northwind Labs" });
    expect(button).toHaveClass("w-full", "pl-16");
    expect(within(button).getByText("Northwind Labs")).toHaveClass("flex-1");
    await userEvent.click(button);
    expect((await screen.findByRole("menu")).closest("[data-side]")).toHaveAttribute("data-side", "top");
  });
  it("opens the switcher's menu under it from a tap or the keyboard, with the sidebar's items, whatever side it opens to in a sidebar", async () => {
    const user = userEvent.setup();
    render(<Shell wordmark={false} phoneLead={<OrgSwitcher name="Northwind Labs" />} />);
    const bar = document.querySelector<HTMLElement>("[data-phone-bar]")!;
    const button = within(bar).getByRole("button", { name: "Northwind Labs" });
    expect(button).toHaveAccessibleDescription("Switch or open settings");
    await user.click(button);
    const menu = await screen.findByRole("menu");
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((i) => i.textContent),
    ).toEqual(["Southwind Retail", "Organization settings"]);
    expect(menu.closest("[data-side]")).toHaveAttribute("data-side", "bottom");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
    expect(button).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(await screen.findByRole("menu")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("menuitem", { name: "Southwind Retail" })).toHaveFocus());
  });
  it.each([
    ["de", de, "Wechseln oder Einstellungen öffnen"],
    ["zh-CN", zhCN, "切换或打开设置"],
  ])("names the switcher by the whole name and describes it in %s", (locale, messages, description) => {
    const long = "Northwind Laboratories for Applied Research and Developments";
    render(
      <LocaleProvider locale={locale} messages={messages}>
        <Shell wordmark={false} phoneLead={<OrgSwitcher name={long} />} />
      </LocaleProvider>,
    );
    const bar = document.querySelector<HTMLElement>("[data-phone-bar]")!;
    expect(within(bar).getByRole("button", { name: long })).toHaveAccessibleDescription(description);
  });
  it("shows the switcher's name and a back link's words while the sidebar is a rail", () => {
    render(
      <Shell
        rail
        wordmark={false}
        phoneLead={
          <>
            <OrgSwitcher name="Northwind Labs" />
            <Sidebar.BackLink href="/">Back to app</Sidebar.BackLink>
          </>
        }
      />,
    );
    const bar = document.querySelector<HTMLElement>("[data-phone-bar]")!;
    expect(within(within(bar).getByRole("button", { name: "Northwind Labs" })).getByText("Northwind Labs")).not.toHaveClass("sr-only");
    const back = within(bar).getByRole("link", { name: "Back to app" });
    expect(within(back).getByText("Back to app")).not.toHaveClass("sr-only");
    expect(back).toHaveClass("max-w-full", "px-12");
    expect(back).not.toHaveClass("w-full");
    expect(back).not.toHaveClass("flex-1");
  });
  it("opens the sidebar sheet, says so, and gives the focus back to the toggle when it closes", async () => {
    render(<Shell brandHref="/" />);
    const toggle = within(document.querySelector<HTMLElement>("[data-phone-bar]")!).getByRole("button", { name: "Open navigation" });
    toggle.focus();
    await userEvent.keyboard("{Enter}");
    expect(await screen.findByRole("dialog", { name: "Navigation" })).toBeInTheDocument();
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(toggle).toHaveAttribute("aria-expanded", "false"));
    await waitFor(() => expect(toggle).toHaveFocus());
  });
  it("closes the sheet from the sidebar's own toggle", async () => {
    render(<Shell brandHref="/" />);
    const toggle = within(document.querySelector<HTMLElement>("[data-phone-bar]")!).getByRole("button", { name: "Open navigation" });
    await userEvent.click(toggle);
    const sheet = await screen.findByRole("dialog", { name: "Navigation" });
    expect(toggle).toHaveAttribute("aria-expanded", "true");
    await userEvent.click(within(sheet).getByRole("button", { name: "Close navigation" }));
    await waitFor(() => expect(toggle).toHaveAttribute("aria-expanded", "false"));
  });
  it("leaves the page header's menu button to wide screens with a collapsed sidebar", () => {
    render(<Shell />);
    const header = screen.getByRole("heading", { level: 1, name: "Request logs" }).closest("header")!;
    const menu = within(header).getByRole("button", { hidden: true });
    expect(menu).toHaveClass("hidden");
    expect(menu).not.toHaveClass("lg:inline-flex");
  });
});

function Console({ locale = "en", messages = {} }: { locale?: string; messages?: UiMessages }) {
  return (
    <LocaleProvider locale={locale} messages={messages}>
      <Sidebar.Provider shortcut={false}>
        <AppFrame
          brandHref="/"
          brandLabel="Kaeso home"
          sidebar={
            <Sidebar aria-label="Console">
              <Sidebar.Content>
                <Sidebar.Group>
                  <Sidebar.Item href="/logs">Request logs</Sidebar.Item>
                  <Sidebar.Item href="/keys">Keys</Sidebar.Item>
                </Sidebar.Group>
              </Sidebar.Content>
            </Sidebar>
          }
        >
          <PageHeader title="Playground" />
          <AppFrame.Body>
            <textarea aria-label="Prompt" />
          </AppFrame.Body>
        </AppFrame>
      </Sidebar.Provider>
    </LocaleProvider>
  );
}

describe("AppFrame's skip link", () => {
  it("is the first stop, and moves the focus past the navigation to the content", async () => {
    const user = userEvent.setup();
    render(<Console />);
    await user.tab();
    const skip = screen.getByRole("link", { name: "Skip to content" });
    expect(skip).toHaveFocus();
    expect(skip).toHaveClass("not-focus:sr-only");
    await user.keyboard("{Enter}");
    const main = screen.getByRole("main");
    expect(main).toHaveFocus();
    expect(skip).toHaveAttribute("href", `#${main.id}`);
    await user.tab();
    expect(screen.getByRole("textbox", { name: "Prompt" })).toHaveFocus();
    expect(main).not.toHaveAttribute("tabindex");
  });
  it("leaves the main region out of the tab order and click focus until it is used", async () => {
    render(<Console />);
    await userEvent.click(screen.getByRole("heading", { name: "Playground" }));
    expect(screen.getByRole("main")).not.toHaveFocus();
    expect(screen.getByRole("main")).not.toHaveAttribute("tabindex");
  });
  it.each<[string, UiMessages, string]>([
    ["de", de, "Zum Inhalt springen"],
    ["zh-CN", zhCN, "跳到主要内容"],
  ])("%s: says so in the page's language", (locale, messages, name) => {
    render(<Console locale={locale} messages={messages} />);
    expect(screen.getByRole("link", { name })).toBeInTheDocument();
  });
  it("gives every frame on a page its own target", () => {
    render(
      <>
        <Console />
        <Console />
      </>,
    );
    const [a, b] = screen.getAllByRole("link", { name: "Skip to content" }).map((l) => l.getAttribute("href"));
    expect(a).not.toBe(b);
    expect(document.querySelector(a!)).toBeInstanceOf(HTMLElement);
  });
});

describe("AppFrame's refs", () => {
  it("forwards MenuButton's ref to its button", () => {
    const ref = createRef<HTMLButtonElement>();
    render(
      <Sidebar.Provider shortcut={false}>
        <AppFrame sidebar={<Sidebar aria-label="Console" />}>
          <PageHeader start={<AppFrame.MenuButton ref={ref} />} title="Request logs" />
        </AppFrame>
      </Sidebar.Provider>,
    );
    expect(ref.current?.tagName).toBe("BUTTON");
    expect(ref.current).toHaveAttribute("data-sidebar-expand");
    expect(ref.current).toHaveAccessibleName("Open navigation");
  });
  it("closes when a switcher's item is chosen, a link followed or a marked control pressed, and stays for a kept-open item, a checkbox or a dialog it opens", async () => {
    const user = userEvent.setup();
    const changes: boolean[] = [];
    render(
      <Sidebar.Provider shortcut={false}>
        <NavSheet open onOpenChange={(o) => changes.push(o)}>
          <Sidebar aria-label="Console">
            <Sidebar.Content>
              <Sidebar.Switcher avatar={null} label="Northwind Labs">
                <Menu.CheckboxItem checked={false}>Compact rows</Menu.CheckboxItem>
                <Menu.Item closeOnClick={false}>Copy id</Menu.Item>
                <Menu.Item>Create organization</Menu.Item>
              </Sidebar.Switcher>
              <Dialog trigger={<button type="button">Rename</button>} title="Rename" />
              <button type="button" data-leaves-navigation="">
                Search
              </button>
            </Sidebar.Content>
          </Sidebar>
        </NavSheet>
      </Sidebar.Provider>,
    );
    const nav = await screen.findByRole("dialog", { name: "Navigation" });
    changes.length = 0;
    await user.click(within(nav).getByRole("button", { name: "Northwind Labs" }));
    await user.click(await screen.findByRole("menuitemcheckbox", { name: "Compact rows" }));
    await user.click(screen.getByRole("menuitem", { name: "Copy id" }));
    expect(changes).toEqual([]);
    await user.click(screen.getByRole("menuitem", { name: "Create organization" }));
    expect(changes).toEqual([false]);
    changes.length = 0;
    await user.click(within(nav).getByRole("button", { name: "Rename" }));
    expect(await screen.findByRole("dialog", { name: "Rename" })).toBeInTheDocument();
    expect(changes).toEqual([]);
    await user.keyboard("{Escape}");
    await user.click(within(nav).getByRole("button", { name: "Search" }));
    expect(changes).toEqual([false]);
  });

  it("forwards NavSheet's ref to the open sheet", async () => {
    const ref = createRef<HTMLDivElement>();
    render(
      <NavSheet ref={ref} open onOpenChange={() => undefined}>
        <a href="/logs">Request logs</a>
      </NavSheet>,
    );
    const sheet = await screen.findByRole("dialog", { name: "Navigation" });
    expect(ref.current).toBe(sheet);
    expect(sheet).toContainElement(screen.getByRole("link", { name: "Request logs" }));
  });
});

describe("AppFrame.Body", () => {
  it("draws the hairline under the band above it only while its content is scrolled under that band", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <PageHeader title="Request logs" />
        <AppFrame.Body data-testid="body">
          <p>Rows</p>
        </AppFrame.Body>
      </Sidebar.Provider>,
    );
    const header = screen.getByRole("banner");
    const body = screen.getByTestId("body");
    expect(header).not.toHaveAttribute("data-k-content-under");
    body.scrollTop = 120;
    fireEvent.scroll(body);
    expect(header).toHaveAttribute("data-k-content-under");
    body.scrollTop = 0;
    fireEvent.scroll(body);
    expect(header).not.toHaveAttribute("data-k-content-under");
  });
  it("takes the hairline away when it leaves", () => {
    const { rerender } = render(
      <>
        <PageHeader title="Request logs" />
        <AppFrame.Body data-testid="body" />
      </>,
    );
    const body = screen.getByTestId("body");
    body.scrollTop = 40;
    fireEvent.scroll(body);
    expect(screen.getByRole("banner")).toHaveAttribute("data-k-content-under");
    rerender(<PageHeader title="Request logs" />);
    expect(screen.getByRole("banner")).not.toHaveAttribute("data-k-content-under");
  });
});

describe("AppFrame's panel", () => {
  it("lets a full-width banner be its top edge, marked so the frame drops its 8px inset above it", () => {
    render(
      <AppFrame sidebar={<nav aria-label="Console" />}>
        <Banner layout="full">This is a read-only demo with sample data.</Banner>
        <PageHeader title="Overview" />
      </AppFrame>,
    );
    const main = screen.getByRole("main");
    expect(main.firstElementChild).toHaveAttribute("data-k-banner", "full");
    expect(main).toHaveClass("frame-panel");
  });

  it("is a panel set inside the frame, beside the sidebar on the frame's ground", () => {
    render(<Console />);
    const main = screen.getByRole("main");
    expect(main).toHaveClass("bg-panel", "frame-panel", "lg:my-8", "lg:mr-8", "lg:rounded-panel", "lg:shadow-panel");
    expect(main.closest("[data-app-frame]")).toHaveClass("bg-panel", "lg:bg-chrome");
    const sidebar = screen.getByRole("navigation", { name: "Console" });
    expect(sidebar).toHaveClass("bg-panel", "lg:bg-chrome");
    expect(sidebar).not.toHaveClass("divider-r");
  });
});

describe("AppFrame's band", () => {
  const setViewport = (width: number) =>
    (window as unknown as { happyDOM: { setViewport: (v: { width: number; height: number }) => void } }).happyDOM.setViewport({ width, height: 800 });

  it("lies over the card above its top edge in a wide window, starting clear of the window's own buttons", () => {
    setViewport(1280);
    const card = (left: number, top: number, width: number) => ({ offsetLeft: left, offsetTop: top, offsetWidth: width });
    const measured = card(240, 40, 1032);
    for (const name of ["offsetLeft", "offsetTop", "offsetWidth"] as const)
      vi.spyOn(HTMLElement.prototype, name, "get").mockImplementation(function (this: HTMLElement) {
        return this.tagName === "MAIN" ? measured[name] : 0;
      });
    render(<Shell band={<span>Tabs here</span>} bandStart={300} />);
    const band = screen.getByText("Tabs here").closest<HTMLElement>("[data-frame-band]")!;
    expect(band.closest("[data-phone-bar]")).toBeNull();
    expect(band.style.left).toBe("240px");
    expect(band.style.width).toBe("1032px");
    expect(band.style.height).toBe("40px");
    expect(band.style.paddingLeft).toBe("60px");
    vi.restoreAllMocks();
  });

  it("is placed before what it holds first measures it, so a window that opens behind others draws its tabs right", () => {
    setViewport(1280);
    vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function (this: HTMLElement) {
      return this.tagName === "MAIN" ? 1032 : 0;
    });
    const seen: string[] = [];
    function Measures() {
      const ref = useRef<HTMLSpanElement>(null);
      useLayoutEffect(() => {
        seen.push(ref.current?.closest<HTMLElement>("[data-frame-band]")?.style.width ?? "");
      }, []);
      return <span ref={ref}>Tabs here</span>;
    }
    render(<Shell band={<Measures />} />);
    expect(seen).toEqual(["1032px"]);
    vi.restoreAllMocks();
  });

  it("sits in the phone bar, before its buttons, in a narrow window", () => {
    setViewport(700);
    render(<Shell band={<span>Tabs here</span>} />);
    const bar = document.querySelector<HTMLElement>("[data-phone-bar]")!;
    const band = within(bar).getByText("Tabs here").closest<HTMLElement>("[data-frame-band]")!;
    const toggle = within(bar).getByRole("button", { name: "Open navigation" });
    expect(band.compareDocumentPosition(toggle) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(document.querySelectorAll("[data-frame-band]")).toHaveLength(1);
  });

  it("takes the place's switcher's place in the phone bar, which keeps it in the navigation sheet", () => {
    setViewport(700);
    render(<Shell wordmark={false} phoneLead={<OrgSwitcher name="Northwind Labs" />} band={<span>Tabs here</span>} />);
    const bar = document.querySelector<HTMLElement>("[data-phone-bar]")!;
    expect(within(bar).getByText("Tabs here")).toBeInTheDocument();
    expect(
      within(bar)
        .getAllByRole("button")
        .map((b) => b.textContent || b.getAttribute("aria-label")),
    ).toEqual(["Open navigation"]);
  });

  it("is left out without a band", () => {
    setViewport(1280);
    render(<Shell />);
    expect(document.querySelector("[data-frame-band]")).toBeNull();
  });
});
