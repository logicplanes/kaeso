import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { translateRoutes } from "~/i18n";
import { queryClient } from "~/query";
import { ORG, PROJECT, signedIn, signedOut } from "~/test/fixtures";
import { methods } from "~/test/fixtures/public";
import { apiKey, projectData } from "~/test/fixtures/project";
import { on, page, requests } from "~/test/network";
import { renderView } from "~/test/render";
import { connectBridge, startingState, type TabsMessage } from "./bridge";
import { TabsApp, copyLink } from "./host";
import * as m from "./model";
import { MOUNTED } from "./model";
import { createTabsStore } from "./store";
import { at, defined } from "~/test/defined";

const KEYS = `/orgs/${ORG}/projects/${PROJECT}/keys`;
const LIMITS = `/orgs/${ORG}/projects/${PROJECT}/limits`;
const MEMBERS = `/orgs/${ORG}/projects/${PROJECT}/members`;
const id = (n: number) => n.toString(16).padStart(24, "0");
// A project's page names its tab with the project, as the window's title does.
const KEYS_TAB = "API keys · Checkout assistant";
const LIMITS_TAB = "Limits · Checkout assistant";

let stops: (() => void)[] = [];
beforeEach(() => {
  signedIn();
  projectData({ keys: [apiKey()] });
  // happy-dom lays nothing out; the window's band is 1000 wide and the page's scroller holds 2000 in 500.
  vi.spyOn(HTMLElement.prototype, "offsetWidth", "get").mockImplementation(function (this: HTMLElement) {
    return this.hasAttribute("data-window-tabs") ? 1000 : 0;
  });
  vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockImplementation(function (this: HTMLElement) {
    return this.hasAttribute("data-frame-body") ? 2000 : 0;
  });
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(function (this: HTMLElement) {
    return this.hasAttribute("data-frame-body") ? 500 : 0;
  });
});
afterEach(() => {
  for (const stop of stops) stop();
  stops = [];
  vi.restoreAllMocks();
});

async function renderTabs(here: string, saved: unknown = null) {
  window.history.replaceState(null, "", here);
  const posted: TabsMessage[] = [];
  const store = createTabsStore(startingState(saved, here));
  const bridge = connectBridge(store, (message) => posted.push(message as unknown as TabsMessage), { copyLink });
  stops.push(bridge.stop);
  translateRoutes(store.routers);
  const view = await renderView(<TabsApp store={store} />);
  await screen.findByRole("tablist", { name: "Tabs" });
  const send = (detail: Record<string, unknown>) => act(() => void window.dispatchEvent(new CustomEvent("kaeso:shell", { detail })));
  const last = () => at(posted, -1);
  return { ...view, store, posted, send, last };
}

const saved = (...urls: string[]) => ({
  current: id(0),
  tabs: urls.map((url, n) => ({ id: id(n), url, title: "", entries: [{ url, title: "" }], index: 0, scroll: 0, busy: false })),
});

const strip = () => within(screen.getByRole("tablist", { name: "Tabs" }));
const shown = (el: Element) => {
  for (let e: Element | null = el; e; e = e.parentElement) if (getComputedStyle(e).display === "none") return false;
  return true;
};
const search = () => screen.queryAllByPlaceholderText("Name or key").find(shown) ?? null;
const visibleBody = () => [...document.querySelectorAll<HTMLElement>("[data-frame-body]")].find(shown) ?? null;
const visibleSkeletons = () => [...document.querySelectorAll(".animate-skeleton")].filter(shown);

describe("a window that draws its pages in tabs", () => {
  it("shows each tab named after its page, the one in front selected", async () => {
    await renderTabs(KEYS, saved(KEYS, LIMITS));
    await waitFor(() =>
      expect(
        strip()
          .getAllByRole("tab")
          .map((t) => t.textContent),
      ).toEqual([KEYS_TAB, "Kaeso"]),
    );
    expect(strip().getByRole("tab", { name: KEYS_TAB })).toHaveAttribute("aria-selected", "true");
    expect(document.title).toMatch(/^API keys · /);
  });

  it("names a project's tabs with the project and the organization's with the page alone", async () => {
    on("GET", "orgs/:org/usage/span", { first_day: "2026-09-01", last_day: "2026-10-15" });
    on("GET", "orgs/:org/usage", { data: [] });
    const { send } = await renderTabs(`/orgs/${ORG}/projects/${PROJECT}/settings`);
    await waitFor(() => expect(strip().getByRole("tab", { name: "Settings · Checkout assistant" })).toHaveAttribute("aria-selected", "true"));
    send({ type: "tab", action: "new", url: `/orgs/${ORG}/analytics` });
    await waitFor(() => expect(strip().getByRole("tab", { name: "Analytics" })).toHaveAttribute("aria-selected", "true"));
    expect(document.title).toMatch(/^Analytics · .+ · Kaeso$/);
  });

  it("names a tab whose page isn't rendered after its page in the navigation once the language changes, until it renders again", async () => {
    const { store } = await renderTabs(KEYS, saved(KEYS, LIMITS));
    act(() => store.dispatch((s) => m.reported(s, id(1), { title: "Grenzen", locale: "de" })));
    expect(strip().getByRole("tab", { name: "Limits" })).toBeInTheDocument();
    act(() => store.dispatch((s) => m.reported(s, id(1), { title: "Account limits", locale: "en" })));
    expect(strip().getByRole("tab", { name: "Account limits" })).toBeInTheDocument();
    act(() => store.dispatch((s) => m.reported(s, id(0), { title: "Schlüssel", locale: "de" })));
    expect(strip().getByRole("tab", { name: "Schlüssel" })).toBeInTheDocument();
  });

  it("switches tabs without drawing the frame again, keeping each page as it was left, without asking for its data again", async () => {
    const { user } = await renderTabs(KEYS, saved(KEYS, LIMITS));
    await user.type(await screen.findByPlaceholderText("Name or key"), "web");
    const frame = document.querySelector("[data-app-frame]");
    const sidebar = screen.getByRole("navigation", { name: "Console" });
    const keysAsked = requests("GET", "orgs/:org/projects/:project/keys").length;

    fireEvent.pointerDown(strip().getByRole("tab", { name: "Kaeso" }), { button: 0, pointerId: 1 });
    await waitFor(() => expect(strip().getByRole("tab", { name: LIMITS_TAB })).toHaveAttribute("aria-selected", "true"));
    expect(search()).toBeNull();
    expect(screen.getByRole("navigation", { name: "Console" })).toBe(sidebar);
    expect(within(sidebar).getByRole("link", { name: "Limits" })).toHaveAttribute("aria-current", "page");

    fireEvent.pointerDown(strip().getByRole("tab", { name: KEYS_TAB }), { button: 0, pointerId: 1 });
    await waitFor(() => expect(search()).toHaveValue("web"));
    expect(document.querySelector("[data-app-frame]")).toBe(frame);
    expect(screen.getByRole("navigation", { name: "Console" })).toBe(sidebar);
    expect(within(sidebar).getByRole("link", { name: "API keys" })).toHaveAttribute("aria-current", "page");
    expect(requests("GET", "orgs/:org/projects/:project/keys")).toHaveLength(keysAsked);
  });

  it("starts a page's data once when a pointer reaches its sidebar link, through the tab in front only", async () => {
    const { store, send, user } = await renderTabs(KEYS, saved(KEYS, LIMITS));
    await screen.findByPlaceholderText("Name or key");
    send({ type: "tab", action: "select", number: 2 });
    await screen.findByRole("heading", { name: "Limits", level: 1 });
    send({ type: "tab", action: "select", number: 1 });
    await screen.findByPlaceholderText("Name or key");
    expect(store.routers()).toHaveLength(2);
    const asked = () => requests("GET", "orgs/:org/projects/:project/sources");
    expect(asked()).toHaveLength(0);

    const routers = store.routers();
    const preloads = routers.map((router) => vi.spyOn(router, "preloadRoute"));
    const sidebar = screen.getByRole("navigation", { name: "Console" });
    await user.hover(within(sidebar).getByRole("link", { name: "Sources" }));
    await waitFor(() => expect(asked()).toHaveLength(1));
    expect(routers.filter((_, n) => at(preloads, n).mock.calls.length > 0)).toEqual([store.active().router]);
    expect(preloads.reduce((sum, preload) => sum + preload.mock.calls.length, 0)).toBe(1);

    await user.click(within(sidebar).getByRole("link", { name: "Sources" }));
    await screen.findByRole("heading", { name: "Sources", level: 1 });
    expect(asked()).toHaveLength(1);
  });

  it("brings a tab forward with its data at once, asking again quietly only for what is older than its kind allows", async () => {
    on("GET", "orgs/:org/projects/:project/usage", page([]));
    const { send } = await renderTabs(KEYS, saved(KEYS, MEMBERS));
    await screen.findByPlaceholderText("Name or key");
    send({ type: "tab", action: "select", number: 2 });
    await screen.findByRole("heading", { name: "Members", level: 1 });
    send({ type: "tab", action: "select", number: 1 });
    await screen.findByPlaceholderText("Name or key");
    const age = (key: readonly unknown[], ms: number) => {
      for (const q of queryClient.getQueryCache().findAll({ queryKey: key })) q.setState({ dataUpdatedAt: Date.now() - ms });
    };
    age(["orgs", ORG, "projects", PROJECT, "keys"], 61_000);
    age(["orgs", ORG, "projects", PROJECT, "members"], 4 * 60_000);
    const keysAsked = requests("GET", "orgs/:org/projects/:project/keys").length;
    const membersAsked = requests("GET", "orgs/:org/projects/:project/members").length;

    send({ type: "tab", action: "select", number: 2 });
    await screen.findByRole("heading", { name: "Members", level: 1 });
    expect(visibleSkeletons()).toHaveLength(0);
    send({ type: "tab", action: "select", number: 1 });
    await screen.findByPlaceholderText("Name or key");
    expect(visibleSkeletons()).toHaveLength(0);
    await waitFor(() => expect(requests("GET", "orgs/:org/projects/:project/keys").length).toBeGreaterThan(keysAsked));
    expect(requests("GET", "orgs/:org/projects/:project/members")).toHaveLength(membersAsked);
  });

  it("goes back and forward in the tab in front only, each tab with its own history", async () => {
    const { store, send, last } = await renderTabs(KEYS);
    await screen.findByPlaceholderText("Name or key");
    await act(() => store.active().router.navigate({ href: LIMITS }));
    send({ type: "tab", action: "new", url: KEYS });
    await waitFor(() => expect(last().tabs).toHaveLength(2));
    expect(last().tabs.map((t) => [t.entries.length, t.index])).toEqual([
      [2, 1],
      [1, 0],
    ]);
    send({ type: "history", action: "back" });
    await waitFor(() => expect(last().tabs[1]).toMatchObject({ url: KEYS, index: 0 }));

    send({ type: "tab", action: "select", number: 1 });
    send({ type: "history", action: "back" });
    await waitFor(() => expect(last().tabs[0]).toMatchObject({ url: KEYS, index: 0 }));
    send({ type: "history", action: "go", delta: 1 });
    await waitFor(() => expect(last().tabs[0]).toMatchObject({ url: LIMITS, index: 1 }));
    expect(last().tabs[1]).toMatchObject({ url: KEYS, index: 0 });
  });

  it(`renders a tab left behind more than ${MOUNTED} others again from the cache, at its scroll, without drawing the frame again`, async () => {
    const urls = Array.from({ length: MOUNTED + 1 }, () => KEYS);
    const { send, last } = await renderTabs(KEYS, saved(...urls));
    await screen.findByPlaceholderText("Name or key");
    defined(visibleBody()).scrollTop = 640;
    const frame = document.querySelector("[data-app-frame]");
    const keysAsked = requests("GET", "orgs/:org/projects/:project/keys").length;
    for (let n = 2; n <= MOUNTED + 1; n += 1) {
      send({ type: "tab", action: "select", id: id(n - 1) });
      await waitFor(() => expect(document.querySelector(`[data-tab="${id(n - 1)}"] [data-frame-body]`)).not.toBeNull());
    }
    await waitFor(() => expect(document.querySelector(`[data-tab="${id(0)}"]`)).toBeNull());
    expect(last().tabs[0]?.scroll).toBe(640);

    send({ type: "tab", action: "select", id: id(0) });
    await waitFor(() => expect(document.querySelector<HTMLElement>(`[data-tab="${id(0)}"] [data-frame-body]`)?.scrollTop).toBe(640));
    expect(document.querySelector("[data-app-frame]")).toBe(frame);
    expect(requests("GET", "orgs/:org/projects/:project/keys")).toHaveLength(keysAsked);
  });

  it("opens a ⌘-clicked or middle-clicked console link in a tab behind this one, and in front with ⇧", async () => {
    const { last } = await renderTabs(KEYS);
    const sidebar = await screen.findByRole("navigation", { name: "Console" });
    const limits = within(sidebar).getByRole("link", { name: "Limits" });
    fireEvent.click(limits, { metaKey: true });
    await waitFor(() => expect(last().tabs.map((t) => t.url)).toEqual([KEYS, LIMITS]));
    expect(last().current).toBe(last().tabs[0]?.id);
    fireEvent(limits, new MouseEvent("auxclick", { bubbles: true, cancelable: true, button: 1, shiftKey: true }));
    await waitFor(() => expect(last().tabs).toHaveLength(3));
    expect(last().current).toBe(last().tabs[1]?.id);
    await waitFor(() =>
      expect(
        strip()
          .getAllByRole("tab")
          .map((t) => t.textContent),
      ).toEqual([KEYS_TAB, LIMITS_TAB, LIMITS_TAB]),
    );
  });

  it("closes, reopens and steps through tabs from the app's menus", async () => {
    const { send, last } = await renderTabs(KEYS, saved(KEYS, LIMITS));
    send({ type: "tab", action: "next" });
    await waitFor(() => expect(last().current).toBe(id(1)));
    send({ type: "tab", action: "close" });
    await waitFor(() => expect(last()).toMatchObject({ current: id(0), closed: 1 }));
    send({ type: "tab", action: "reopen" });
    await waitFor(() => expect(last()).toMatchObject({ current: id(1), closed: 0 }));
    send({ type: "tab", action: "previous" });
    await waitFor(() => expect(last().current).toBe(id(0)));
    send({ type: "tab", action: "new", url: "//example.com/elsewhere" });
    await waitFor(() => expect(last().tabs).toHaveLength(3));
    expect(last().tabs[1]?.url).toMatch(/^\/(?!\/)/);
    expect(JSON.stringify(last())).not.toContain("example.com");
  });

  it("closes a tab with its close button, the window staying while others are open", async () => {
    const post = vi.fn();
    Object.defineProperty(window, "kaesoShell", { configurable: true, value: { platform: "macos", post } });
    stops.push(() => Reflect.deleteProperty(window, "kaesoShell"));
    const { user, last } = await renderTabs(KEYS, saved(KEYS, LIMITS));
    const tab = defined(at(strip().getAllByRole("tab"), 1).closest<HTMLElement>("[data-window-tab]"));
    await user.click(within(tab).getByLabelText("Close tab"));
    await waitFor(() => expect(last().tabs.map((t) => t.url)).toEqual([KEYS]));
    expect(post).not.toHaveBeenCalledWith({ type: "close-window" });
  });

  it("asks the app to close the window when the last tab's close button is pressed", async () => {
    const post = vi.fn();
    Object.defineProperty(window, "kaesoShell", { configurable: true, value: { platform: "macos", post } });
    stops.push(() => Reflect.deleteProperty(window, "kaesoShell"));
    const { user } = await renderTabs(KEYS);
    const tab = defined(strip().getByRole("tab").closest<HTMLElement>("[data-window-tab]"));
    await user.click(within(tab).getByLabelText("Close tab"));
    expect(post).toHaveBeenCalledWith({ type: "close-window" });
  });

  it("shows a page outside the frame on its own, and the frame once the tab moves to a page in it", async () => {
    await renderTabs(`/sign-in?next=${encodeURIComponent(KEYS)}`);
    expect(await screen.findByPlaceholderText("Name or key")).toBeInTheDocument();
    expect(screen.getByRole("navigation", { name: "Console" })).toBeInTheDocument();
    expect(document.querySelector(`[data-frame-body]`)?.closest("[data-app-frame]")).not.toBeNull();
  });

  it("sends a person without a session to sign in, with no frame around the sign-in page", async () => {
    signedOut();
    on("GET", "auth/methods", methods());
    const store = createTabsStore(startingState(null, KEYS));
    await renderView(<TabsApp store={store} />);
    expect(await screen.findByRole("heading", { name: "Sign in", level: 1 })).toBeInTheDocument();
    expect(store.active().router.state.location.search).toEqual({ next: KEYS });
    expect(screen.queryByRole("navigation", { name: "Console" })).not.toBeInTheDocument();
    expect(screen.queryByRole("tablist")).not.toBeInTheDocument();
  });

  it("starts the tabs clear of the window's own buttons", async () => {
    document.documentElement.style.setProperty("--k-shell-leading", "194px");
    stops.push(() => document.documentElement.style.removeProperty("--k-shell-leading"));
    await renderTabs(KEYS);
    expect(document.querySelector<HTMLElement>("[data-frame-band]")?.style.paddingLeft).toBe("194px");
  });

  it("opens, duplicates, moves, closes the others of and copies the link of a tab from the strip", async () => {
    const { user, last } = await renderTabs(KEYS, saved(KEYS, LIMITS));
    await user.click(screen.getByRole("button", { name: "New tab" }));
    await waitFor(() => expect(last().tabs).toHaveLength(3));
    expect(last().current).toBe(last().tabs[2]?.id);

    fireEvent.contextMenu(at(strip().getAllByRole("tab"), 0));
    await user.click(await screen.findByRole("menuitem", { name: "Duplicate tab" }));
    await waitFor(() => expect(last().tabs.map((t) => t.url)).toEqual([KEYS, KEYS, LIMITS, expect.any(String)]));

    fireEvent.contextMenu(at(strip().getAllByRole("tab"), 0));
    await user.click(await screen.findByRole("menuitem", { name: "Copy link" }));
    await waitFor(async () => expect(await navigator.clipboard.readText()).toBe(`${window.location.origin}${KEYS}`));

    const first = at(strip().getAllByRole("tab"), 0);
    first.setPointerCapture = () => undefined;
    fireEvent.pointerDown(first, { button: 0, pointerId: 2, clientX: 100 });
    fireEvent.pointerMove(first, { pointerId: 2, clientX: 900 });
    fireEvent.pointerUp(first, { pointerId: 2, clientX: 900 });
    await waitFor(() => expect(last().tabs.at(-1)?.id).toBe(id(0)));

    fireEvent.contextMenu(at(strip().getAllByRole("tab"), 0));
    await user.click(await screen.findByRole("menuitem", { name: "Close other tabs" }));
    await waitFor(() => expect(last().tabs).toHaveLength(1));
  });
});
