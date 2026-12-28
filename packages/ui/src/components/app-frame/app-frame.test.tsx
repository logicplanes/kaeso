import { createRef, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { lazyModulesSettled } from "../../utils/lazy-module.js";
import { whenIdle } from "../../utils/when-idle.js";
import { AppFrame } from "./app-frame.js";
import { useAppFrame } from "./frame-context.js";
import { NavSheet } from "./nav-sheet.js";
import { PageHeader } from "../page-header/page-header.js";
import { Sidebar } from "../sidebar/sidebar.js";
import { AppSidebar } from "../app-sidebar/app-sidebar.js";
import { Button } from "../button/button.js";
import { Banner } from "../banner/banner.js";
import { Menu } from "../menu/menu.js";
import { Dialog } from "../dialog/dialog.js";
import { Section } from "../section/section.js";
import { List } from "../list/list.js";
import { Tabs } from "../tabs/tabs.js";
import { Toolbar } from "../toolbar/toolbar.js";
import { phone } from "../../../test/phone.js";
import { icons } from "../../icons/vocabulary.js";
import { LocaleProvider, type UiMessages } from "../../i18n/index.js";
import de from "../../i18n/locales/de.js";
import zhCN from "../../i18n/locales/zh-CN.js";

const setViewport = (width: number) =>
  (window as unknown as { happyDOM: { setViewport: (v: { width: number; height: number }) => void } }).happyDOM.setViewport({ width, height: 800 });

beforeEach(() => setViewport(1280));
afterEach(() => void vi.restoreAllMocks());

function Page({ children = <p>Rows</p>, ...props }: { description?: string; place?: string; children?: ReactNode }) {
  return (
    <Sidebar.Provider shortcut={false}>
      <AppFrame.Settings title="Members" actions={<Button size="sm">Invite member</Button>} {...props}>
        {children}
      </AppFrame.Settings>
    </Sidebar.Provider>
  );
}

describe("AppFrame.Settings", () => {
  it("scrolls the page in its body, marked as the page's scroller", () => {
    render(<Page />);
    expect(screen.getByText("Rows").closest("[data-frame-body]")).toHaveClass("overflow-y-auto", "overscroll-contain");
  });

  it("marks the head, which holds the title and the actions beside it and nothing under them", () => {
    render(<Page />);
    const head = document.querySelector<HTMLElement>("[data-settings-head]")!;
    expect([...head.children]).toEqual([
      screen.getByRole("heading", { level: 1, name: "Members" }),
      screen.getByRole("button", { name: "Invite member" }).parentElement,
    ]);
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
    expect(title).toHaveClass("flex-1", "min-w-0");
  });
  it("makes the actions' line no taller than the title's, so a header with actions is as tall as one without", () => {
    render(<Page description="People in the organization and their rights in it." />);
    const actions = screen.getByRole("button", { name: "Invite member" }).parentElement!;
    expect(actions).toHaveClass("min-h-32");
    expect(actions.className.split(" ")).not.toContain("h-34");
  });
  it("keeps the actions on the title's line without a description", () => {
    render(<Page />);
    const line = document.querySelector<HTMLElement>("[data-settings-head]")!;
    expect(line).toContainElement(screen.getByRole("heading", { level: 1, name: "Members" }));
    expect(line).toContainElement(screen.getByRole("button", { name: "Invite member" }));
  });
  it("says quietly beside the title whose page it is, and leaves the title its own name", () => {
    render(<Page place="Northwind Labs" />);
    expect(screen.getByRole("heading", { level: 1 })).toHaveAccessibleName("Members");
    expect(screen.getByText("Northwind Labs")).toHaveClass("text-fg-tertiary");
    // The apps for Mac, installed ones too, know the title by this.
    expect(document.querySelector(".settings-column > header > h1")).toHaveTextContent("Members Northwind Labs");
  });

  it("on a phone, puts the title over its place and the actions in the page's bar, and starts the page with the description", () => {
    phone();
    render(<Page description="People in the organization and their rights in it." place="Northwind Labs" />);
    const bar = screen.getByRole("heading", { level: 1, name: "Members" }).closest<HTMLElement>("[data-page-bar]")!;
    expect(within(bar).getByText("Northwind Labs")).toBeInTheDocument();
    expect(within(bar).getByRole("button", { name: "Invite member" })).toBeInTheDocument();
    expect(within(bar).getByRole("button", { name: "Open navigation" })).toBeInTheDocument();
    expect(screen.getAllByRole("heading", { level: 1 })).toHaveLength(1);
    expect(screen.getByText("People in the organization and their rights in it.").closest("[data-frame-body]")).not.toBeNull();
    expect(document.querySelector("[data-settings-head]")).toBeNull();
  });
  it("begins a first section 32px under the title, and keeps its room under the deprecated description as it was", () => {
    const first = (
      <Section spacing="settings" title="Details">
        Rows
      </Section>
    );
    const section = () => screen.getByRole("heading", { level: 2 }).closest("section")!;
    const { rerender } = render(<Page>{first}</Page>);
    expect(section()).toHaveClass("first:mt-16");
    expect(section().parentElement).toHaveClass("pt-16");
    rerender(<Page description="People in the organization and their rights in it.">{first}</Page>);
    expect(section()).toHaveClass("first:mt-32");
    expect(section().parentElement).toHaveClass("mt-24");
    rerender(first);
    expect(section(), "outside a settings page").toHaveClass("first:mt-32");
  });
  it("on a phone, begins with the content under the bar, or with the deprecated description over it", () => {
    phone();
    const { rerender } = render(<Page />);
    expect(screen.getByText("Rows").parentElement).not.toHaveClass("mt-8");
    rerender(<Page description="People in the organization and their rights in it." />);
    expect(screen.getByText("Rows").parentElement).toHaveClass("mt-8");
  });
  it("on a phone, runs a list from edge to edge instead of in a card", () => {
    const list = <List aria-label="Members" items={[{ id: "a", title: "Ada Okafor" }]} />;
    const { unmount } = render(<Page>{list}</Page>);
    expect(screen.getByRole("grid", { name: "Members" })).toHaveClass("rounded-group");
    unmount();
    phone();
    render(<Page>{list}</Page>);
    expect(screen.getByRole("grid", { name: "Members" })).not.toHaveClass("rounded-group");
  });
  it("without the sidebar, spans the panel on the phone bar's gutter, and beside it centres a column of its own", () => {
    const column = () => screen.getByText("Rows").closest(".settings-column");
    const { unmount } = render(<Page />);
    expect(column()).toHaveClass("w-full", "px-gutter", "mx-auto", "max-w-settings");
    unmount();
    phone();
    render(<Page />);
    expect(column()).toHaveClass("w-full", "px-gutter");
    expect(column()).not.toHaveClass("max-w-settings");
  });
  it("centres its column beside an app sidebar's rail too, in a window where any other sidebar would have given way", () => {
    setViewport(900);
    render(
      <AppSidebar.Provider shortcut={false}>
        <AppFrame.Settings title="Members">Rows</AppFrame.Settings>
      </AppSidebar.Provider>,
    );
    expect(document.querySelector(".settings-column")).toHaveClass("mx-auto", "max-w-settings");
  });
  it("leaves the page around a frame that stands in it its only h1", () => {
    render(
      <Sidebar.Provider shortcut={false}>
        <AppFrame fill="parent" sidebar={null}>
          <AppFrame.Settings title="Members">Rows</AppFrame.Settings>
        </AppFrame>
      </Sidebar.Provider>,
    );
    expect(screen.getByRole("heading", { name: "Members" })).toHaveProperty("tagName", "H2");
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
    expect(row).toHaveClass("phone-bar-line");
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
    expect(row).toHaveClass("phone-bar-line");
    const [lead, end] = [...row.children];
    expect(lead).toHaveTextContent("Northwind Labs");
    expect(end).toContainElement(within(bar).getByRole("button", { name: "Open navigation" }));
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
    expect(button).toHaveClass("max-w-full", "min-w-0", "ps-12");
    expect(button).not.toHaveClass("w-full");
    expect(button).not.toHaveClass("pl-16");
    const name = within(button).getByText(long);
    expect(name).toHaveClass("min-w-0", "truncate");
    expect(name).not.toHaveClass("flex-1");
    expect(bar.firstElementChild).toHaveClass("phone-bar-line");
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
    expect(button).toHaveClass("w-full", "ps-8");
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
  it("shows the page header's menu button beside a wide window's sidebar only once that is collapsed", () => {
    render(<Shell />);
    const header = screen.getByRole("heading", { level: 1, name: "Request logs" }).closest("header")!;
    const menu = within(header).getByRole("button", { hidden: true });
    expect(menu).toHaveClass("beside:hidden");
    expect(menu).not.toHaveClass("beside:inline-flex");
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

describe("the keys that scroll", () => {
  const Reading = ({ fill }: { fill?: "parent" }) => (
    <Sidebar.Provider shortcut={false}>
      <AppFrame
        fill={fill}
        sidebar={
          <Sidebar aria-label="Console">
            <Sidebar.Content>
              <Sidebar.Item href="#limits">Limits</Sidebar.Item>
            </Sidebar.Content>
          </Sidebar>
        }
      >
        <AppFrame.Body>
          <button type="button">Copy page</button>
        </AppFrame.Body>
      </AppFrame>
    </Sidebar.Provider>
  );
  const page = () => document.querySelector<HTMLElement>("[data-frame-body]")!;
  const press = (key: string) => fireEvent.keyDown(document.activeElement ?? document.body, { key });

  // They come once the page is idle.
  const loaded = () => act(() => new Promise<void>((done) => whenIdle(() => void import("./frame-keys.js").then(() => setTimeout(done)))));

  // Which element a key scrolls is the browser's own: the one with the focus (frame.spec.ts of the docs).
  it("reach the page while nothing in it has the focus, and leave no stop for Tab behind", async () => {
    render(<Reading />);
    await loaded();
    press("a");
    expect(document.body).toHaveFocus();
    press("PageDown");
    expect(page()).toHaveFocus();
    act(() => screen.getByRole("button", { name: "Copy page" }).focus());
    expect(page()).not.toHaveAttribute("tabindex");
  });
  it("reach the page from the panel that Skip to content led to", async () => {
    render(<Reading />);
    await loaded();
    act(() => screen.getByRole("link", { name: "Skip to content" }).click());
    expect(screen.getByRole("main")).toHaveFocus();
    press(" ");
    expect(page()).toHaveFocus();
  });
  it("reach the page from a link that was clicked in the navigation, and stay with one reached by keyboard", async () => {
    render(<Reading />);
    await loaded();
    const link = screen.getByRole("link", { name: "Limits" });
    act(() => link.focus());
    press("ArrowDown");
    expect(link).toHaveFocus();
    fireEvent.click(link, { detail: 1 });
    press("ArrowDown");
    expect(page()).toHaveFocus();
    act(() => link.focus());
    fireEvent.click(link, { detail: 1 });
    press("Tab");
    press("ArrowDown");
    expect(link).toHaveFocus();
  });
  it("stay with a control, with whoever answered them, behind an open layer and beside a frame that stands in a page", async () => {
    const { unmount } = render(<Reading />);
    await loaded();
    const copy = screen.getByRole("button", { name: "Copy page" });
    act(() => copy.focus());
    press(" ");
    expect(copy).toHaveFocus();
    act(() => copy.blur());
    const answered = (e: KeyboardEvent) => e.preventDefault();
    document.body.addEventListener("keydown", answered);
    press("ArrowDown");
    document.body.removeEventListener("keydown", answered);
    expect(document.body).toHaveFocus();
    const backdrop = document.body.appendChild(document.createElement("div"));
    backdrop.dataset.backdrop = "";
    press("ArrowDown");
    backdrop.remove();
    expect(document.body).toHaveFocus();
    unmount();
    render(<Reading fill="parent" />);
    await loaded();
    press("ArrowDown");
    expect(document.body).toHaveFocus();
  });
});

describe("the navigation over the page", () => {
  it("names its pages where the sidebar beside the page shows icons alone, and has no switch for that", async () => {
    setViewport(390);
    render(
      <Sidebar.Provider shortcut={false} defaultRail>
        <AppFrame
          sidebar={
            <Sidebar aria-label="Console">
              <Sidebar.Brand>
                <Sidebar.RailToggle />
                <Sidebar.CollapseToggle />
              </Sidebar.Brand>
              <Sidebar.Content>
                <Sidebar.Item icon={icons.limit} href="#limits">
                  Limits
                </Sidebar.Item>
              </Sidebar.Content>
            </Sidebar>
          }
        >
          <PageHeader start={<AppFrame.MenuButton />} title="Limits" />
        </AppFrame>
      </Sidebar.Provider>,
    );
    await userEvent.click(screen.getAllByRole("button", { name: "Open navigation" })[0]!);
    const sheet = await screen.findByRole("dialog", { name: "Navigation" });
    expect(within(sheet).getByText("Limits")).not.toHaveClass("sr-only");
    expect(within(sheet).queryByRole("button", { name: "Icons only" })).toBeNull();
    expect(within(sheet).getByRole("button", { name: "Close navigation" })).toBeInTheDocument();
    expect(within(sheet).getByRole("navigation")).toHaveClass("w-full");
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
    expect(main).toHaveClass("bg-panel", "frame-panel");
    expect(main.closest("[data-app-frame]")).toHaveClass("frame-ground");
    const sidebar = screen.getByRole("navigation", { name: "Console" });
    expect(sidebar).toHaveClass("bg-chrome");
    expect(sidebar).not.toHaveClass("divider-r");
  });
});

describe("the page's own bar in a small window", () => {
  const Tabbed = ({ body = "list" }: { body?: string }) => {
    const [tab, setTab] = useState("active");
    return (
      <Sidebar.Provider shortcut={false}>
        <AppFrame sidebar={<Sidebar aria-label="Console">{null}</Sidebar>}>
          <PageHeader
            start={<AppFrame.MenuButton />}
            title="API keys"
            place="Checkout assistant"
            tabs={
              <Tabs variant="pill" value={tab} onValueChange={setTab}>
                <Tabs.List aria-label="Keys">
                  <Tabs.Tab value="active">Active</Tabs.Tab>
                  <Tabs.Tab value="archived">Archived</Tabs.Tab>
                </Tabs.List>
              </Tabs>
            }
          />
          {body === "none" ? null : (
            <AppFrame.Body key={tab} top={<Toolbar aria-label="Filters">Search</Toolbar>}>
              <p>{tab} keys</p>
            </AppFrame.Body>
          )}
        </AppFrame>
      </Sidebar.Provider>
    );
  };
  const bodyOf = (el: HTMLElement) => el.closest("[data-frame-body]");

  // That it is hidden is measured in a browser (apps/console/first-load/small-window.spec.ts).
  it("leaves the frame its bar where that shows what nothing else does", () => {
    phone();
    const { rerender } = render(<Shell />);
    const frame = () => document.querySelector("[data-app-frame]");
    expect(frame()).not.toHaveAttribute("data-keeps-bar");
    rerender(<Shell phoneLead={<OrgSwitcher name="Northwind Labs" />} />);
    expect(frame()).toHaveAttribute("data-keeps-bar");
    rerender(<Shell phoneActions={<Button size="sm" icon={icons.search} aria-label="Search" />} />);
    expect(frame()).toHaveAttribute("data-keeps-bar");
  });

  it("keeps what was typed, chosen and opened when a turned tablet crosses the width of the sidebar", async () => {
    const Turned = ({ settings = false }: { settings?: boolean }) => (
      <Sidebar.Provider shortcut={false}>
        <AppFrame sidebar={<Sidebar aria-label="Console">{null}</Sidebar>}>
          {settings ? (
            <AppFrame.Settings title="Preferences">
              <input aria-label="Name" />
            </AppFrame.Settings>
          ) : (
            <>
              <PageHeader
                start={<AppFrame.MenuButton />}
                title="API keys"
                tabs={
                  <Tabs variant="pill" defaultValue="active">
                    <Tabs.List aria-label="Keys">
                      <Tabs.Tab value="active">Active</Tabs.Tab>
                      <Tabs.Tab value="archived">Archived</Tabs.Tab>
                    </Tabs.List>
                  </Tabs>
                }
              />
              <AppFrame.Body top={<Toolbar aria-label="Filters">Search</Toolbar>}>
                <input aria-label="Name" />
              </AppFrame.Body>
            </>
          )}
        </AppFrame>
      </Sidebar.Provider>
    );
    const { rerender } = render(<Turned />);
    const cross = async () => {
      const field = screen.getByRole("textbox", { name: "Name" });
      await userEvent.type(field, "checkout-web");
      for (const width of [820, 600, 820, 1280]) {
        act(() => setViewport(width));
        expect(screen.getByRole("textbox", { name: "Name" }), `at ${width}px`).toBe(field);
        expect(field).toHaveValue("checkout-web");
      }
    };
    await userEvent.click(screen.getByRole("tab", { name: "Archived" }));
    await cross();
    expect(screen.getByRole("tab", { name: "Archived" })).toHaveAttribute("aria-selected", "true");
    rerender(<Turned settings />);
    await cross();
  });

  it("keeps the page when its toolbar comes or goes", async () => {
    const Rows = ({ many }: { many: boolean }) => (
      <AppFrame.Body top={many && <Toolbar aria-label="Filters">Search</Toolbar>}>
        <input aria-label="Name" />
      </AppFrame.Body>
    );
    const { rerender } = render(<Rows many={false} />);
    const field = screen.getByRole("textbox", { name: "Name" });
    rerender(<Rows many />);
    expect(screen.getByRole("toolbar")).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Name" })).toBe(field);
  });

  it("hands the focus to the next page's menu button when a link in the navigation takes the first one's away", async () => {
    phone();
    const Pages = () => {
      const [page, setPage] = useState("Keys");
      return (
        <Sidebar.Provider shortcut={false}>
          <AppFrame
            sidebar={
              <Sidebar aria-label="Console">
                <Sidebar.Item icon={icons.key} onClick={() => setPage("Limits")}>
                  Limits
                </Sidebar.Item>
              </Sidebar>
            }
          >
            <PageHeader key={page} start={<AppFrame.MenuButton />} title={page} />
          </AppFrame>
        </Sidebar.Provider>
      );
    };
    render(<Pages />);
    // Opened anew, nothing on the page has the focus.
    expect(document.body).toHaveFocus();
    await userEvent.click(within(document.querySelector<HTMLElement>("[data-page-bar]")!).getByRole("button", { name: "Open navigation" }));
    await userEvent.click(await screen.findByRole("button", { name: "Limits" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Limits", hidden: true })).toBeInTheDocument();
    await waitFor(() => expect(within(document.querySelector<HTMLElement>("[data-page-bar]")!).getByRole("button", { name: "Open navigation" })).toHaveFocus());
  });

  it("opens the navigation for an app's own button too, whatever its click handler is given", async () => {
    phone();
    const Own = () => <Button onClick={useAppFrame().openNav}>Pages</Button>;
    render(
      <Sidebar.Provider shortcut={false}>
        <AppFrame sidebar={<Sidebar aria-label="Console">{null}</Sidebar>}>
          <Own />
        </AppFrame>
      </Sidebar.Provider>,
    );
    await userEvent.click(screen.getByRole("button", { name: "Pages" }));
    expect(await screen.findByRole("dialog", { name: "Navigation" })).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Navigation" })).toBeNull());
  });

  it("opens the navigation from the page's menu button, says so, and gives it the focus back", async () => {
    phone();
    render(<Tabbed />);
    const bar = document.querySelector<HTMLElement>("[data-page-bar]")!;
    const menu = within(bar).getByRole("button", { name: "Open navigation" });
    expect(menu).toHaveAttribute("aria-haspopup", "dialog");
    expect(menu).toHaveAttribute("aria-expanded", "false");
    menu.focus();
    await userEvent.keyboard("{Enter}");
    expect(await screen.findByRole("dialog", { name: "Navigation" })).toBeInTheDocument();
    expect(menu).toHaveAttribute("aria-expanded", "true");
    await userEvent.keyboard("{Escape}");
    await waitFor(() => expect(menu).toHaveFocus());
  });

  it("scrolls its tabs and what stands over the content away with the page; beside the sidebar they stand still", () => {
    const { unmount } = render(<Tabbed />);
    expect(bodyOf(screen.getByRole("tablist"))).toBeNull();
    expect(bodyOf(screen.getByRole("toolbar"))).toBeNull();
    expect(screen.queryByText("Checkout assistant")).toBeNull();
    unmount();
    phone();
    render(<Tabbed />);
    expect(bodyOf(screen.getByRole("tablist"))).not.toBeNull();
    expect(bodyOf(screen.getByRole("toolbar"))).not.toBeNull();
    expect(screen.getByRole("tablist").compareDocumentPosition(screen.getByRole("toolbar")) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(screen.getByText("Checkout assistant")).toBeInTheDocument();
  });

  it("keeps the tabs and the keyboard's place in them when a tab brings a body of its own", async () => {
    phone();
    render(<Tabbed />);
    const tabs = screen.getByRole("tablist");
    await userEvent.click(screen.getByRole("tab", { name: "Archived" }));
    expect(await screen.findByText("archived keys")).toBeInTheDocument();
    expect(screen.getByRole("tablist")).toBe(tabs);
    expect(bodyOf(tabs)).toBe(bodyOf(screen.getByText("archived keys")));
    expect(screen.getByRole("tab", { name: "Archived" })).toHaveFocus();
  });

  it("keeps the tabs under the bar on a page without a body", () => {
    phone();
    render(<Tabbed body="none" />);
    expect(screen.getByRole("tablist").closest("[data-page-bar]")).not.toBeNull();
  });

  it("shows a menu that waits beside the screen with the tap, and opens it right after", async () => {
    phone();
    render(
      <Sidebar.Provider shortcut={false}>
        <AppFrame phoneScreen sidebar={<nav aria-label="Console">Pages</nav>}>
          <PageHeader start={<AppFrame.MenuButton />} title="API keys" />
        </AppFrame>
      </Sidebar.Provider>,
    );
    const button = within(document.querySelector<HTMLElement>("[data-page-bar]")!).getByRole("button", { name: "Open navigation" });
    fireEvent.pointerDown(button);
    await act(() => lazyModulesSettled());
    const menu = await waitFor(() => document.querySelector<HTMLElement>("[data-nav-sheet][data-waiting]") ?? Promise.reject(new Error("not built")));
    expect(menu).not.toHaveAttribute("role");
    expect(menu).not.toHaveAttribute("aria-label");
    menu.style.transform = "translateX(-390px)";
    fireEvent.click(button);
    expect(menu).toHaveAttribute("data-entering");
    expect(menu.style.transform).toBe("");
    expect(button).toHaveAttribute("aria-expanded", "false");
    await waitFor(() => expect(button).toHaveAttribute("aria-expanded", "true"));
    expect(menu).not.toHaveAttribute("data-entering");
    expect(menu).not.toHaveAttribute("data-waiting");
    expect(await screen.findByRole("dialog", { name: "Navigation" })).toBe(menu);
  });

  it("takes a menu back that isn't open yet when the button is pressed again at once, and shows it with a third press", async () => {
    phone();
    render(
      <Sidebar.Provider shortcut={false}>
        <AppFrame phoneScreen sidebar={<nav aria-label="Console">Pages</nav>}>
          <PageHeader start={<AppFrame.MenuButton />} title="API keys" />
        </AppFrame>
      </Sidebar.Provider>,
    );
    const button = within(document.querySelector<HTMLElement>("[data-page-bar]")!).getByRole("button", { name: "Open navigation" });
    fireEvent.pointerDown(button);
    await act(() => lazyModulesSettled());
    const menu = await waitFor(() => document.querySelector<HTMLElement>("[data-nav-sheet][data-waiting]") ?? Promise.reject(new Error("not built")));
    fireEvent.click(button);
    expect(menu).toHaveAttribute("data-entering");
    fireEvent.click(button);
    expect(menu).not.toHaveAttribute("data-entering");
    await act(() => new Promise((r) => setTimeout(r, 60)));
    expect(menu).toHaveAttribute("data-waiting");
    expect(button).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(button);
    await waitFor(() => expect(button).toHaveAttribute("aria-expanded", "true"));
    // Open, and not yet over the button, a further press closes it as well.
    fireEvent.click(button);
    await waitFor(() => expect(button).toHaveAttribute("aria-expanded", "false"));
  });

  it("draws the sidebar only beside a wide window's page, and in a small one only when asked", async () => {
    phone();
    render(<Shell />);
    expect(screen.queryByRole("navigation", { name: "Console", hidden: true })).toBeNull();
    await userEvent.click(within(document.querySelector<HTMLElement>("[data-page-bar]")!).getByRole("button", { name: "Open navigation" }));
    expect(await screen.findByRole("navigation", { name: "Console" })).toBeInTheDocument();
  });
});

describe("AppFrame's band", () => {
  it("lies over the card above its top edge in a wide window, starting clear of the window's own buttons", async () => {
    setViewport(1280);
    const card = (left: number, top: number, width: number) => ({ offsetLeft: left, offsetTop: top, offsetWidth: width });
    const measured = card(240, 40, 1032);
    for (const name of ["offsetLeft", "offsetTop", "offsetWidth"] as const)
      vi.spyOn(HTMLElement.prototype, name, "get").mockImplementation(function (this: HTMLElement) {
        return this.tagName === "MAIN" ? measured[name] : 0;
      });
    render(<Shell band={<span>Tabs here</span>} bandStart={300} />);
    await act(() => lazyModulesSettled());
    const band = screen.getByText("Tabs here").closest<HTMLElement>("[data-frame-band]")!;
    expect(band.closest("[data-phone-bar]")).toBeNull();
    expect(band.style.left).toBe("240px");
    expect(band.style.width).toBe("1032px");
    expect(band.style.height).toBe("40px");
    expect(band.style.paddingLeft).toBe("60px");
    vi.restoreAllMocks();
  });

  it("is placed before what it holds first measures it, so a window that opens behind others draws its tabs right", async () => {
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
    await act(() => lazyModulesSettled());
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
