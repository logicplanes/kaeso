import { afterEach, describe, expect, it, vi } from "vitest";
import { connectBridge, message, ownPath, startingState, type TabsMessage } from "./bridge";
import { pageIcon } from "../page-icon";
import * as m from "./model";
import { createTabsStore } from "./store";
import { at } from "~/test/defined";

const ID = "0123456789abcdef01234567";
const OTHER = "fedcba9876543210fedcba98";

describe("the tabs the app keeps for a window", () => {
  it("bring the window's tabs back with their history, the current one at the page the window opened", () => {
    const saved = {
      current: OTHER,
      tabs: [
        { id: ID, url: "/a", title: "Overview", scroll: 120, entries: [{ url: "/a", title: "Overview" }], index: 0 },
        {
          id: OTHER,
          url: "/b",
          title: "Limits",
          entries: [
            { url: "/c", title: "API keys" },
            { url: "/b", title: "Limits" },
          ],
          index: 1,
        },
      ],
    };
    const state = startingState(saved, "/b");
    expect(state.current).toBe(OTHER);
    expect(state.tabs.map((t) => [t.title, t.scroll, t.index])).toEqual([
      ["Overview", 120, 0],
      ["Limits", 0, 1],
    ]);
    const back = startingState(saved, "/settings/account/profile?from=sso");
    expect(back.tabs[1]?.entries.map((e) => e.href)).toEqual(["/c", "/b", "/settings/account/profile?from=sso"]);
  });

  it("take a tab kept with its address alone, and start the first tab in front when none is named", () => {
    const state = startingState({ tabs: [{ id: ID, url: "/a" }, null, { id: OTHER }] }, "/a");
    expect(state.tabs.map((t) => [t.id, t.entries.map((e) => e.href), t.index])).toEqual([[ID, ["/a"], 0]]);
    expect(state.current).toBe(ID);
  });

  it("bring each tab back with its page's icon before the page renders again", () => {
    const state = startingState(
      {
        current: ID,
        tabs: [
          { id: ID, url: "/orgs/org_1/analytics" },
          { id: OTHER, url: "/orgs/org_1/projects", entries: [{ url: "/orgs/org_1/projects" }, { url: "/sign-in" }], index: 0 },
        ],
      },
      "/orgs/org_1/analytics",
    );
    expect(state.tabs.map((t) => t.icon)).toEqual([pageIcon("/orgs/org_1/analytics"), pageIcon("/orgs/org_1/projects")]);
    expect(state.tabs[1]?.icon).toBeDefined();
  });

  it("start a new window, or one whose kept tabs are unreadable, with one tab at its page", () => {
    for (const saved of [null, "tabs", { tabs: "none" }, { tabs: [{ id: "not hex", url: "/a" }] }, { tabs: [{ id: ID, entries: "none" }] }]) {
      const state = startingState(saved, "/orgs/org_1");
      expect(state.tabs.map((t) => t.entries.map((e) => e.href))).toEqual([["/orgs/org_1"]]);
    }
  });

  it("never take an address outside this console", () => {
    const state = startingState(
      { current: ID, tabs: [{ id: ID, url: "/a", entries: [{ url: "https://example.com" }, { url: "//example.com" }, { url: "/b" }] }] },
      "/b",
    );
    expect(state.tabs[0]?.entries.map((e) => e.href)).toEqual(["/b"]);
    expect([ownPath("/keys"), ownPath("//example.com"), ownPath("https://example.com"), ownPath("/\\example.com"), ownPath(4)]).toEqual([
      "/keys",
      undefined,
      undefined,
      undefined,
      undefined,
    ]);
  });

  it("are posted with each tab's address, history and scroll, the closed count and the pages visited", () => {
    const state = startingState(
      { current: ID, tabs: [{ id: ID, url: "/a", title: "Overview", scroll: 40, entries: [{ url: "/a", title: "Overview" }], index: 0 }] },
      "/a",
    );
    expect(message({ ...state, visited: [{ href: "/a", title: "Overview" }] })).toEqual({
      type: "tabs",
      current: ID,
      tabs: [{ id: ID, url: "/a", title: "Overview", busy: false, scroll: 40, entries: [{ url: "/a", title: "Overview" }], index: 0 }],
      closed: 0,
      visited: [{ url: "/a", title: "Overview" }],
    });
  });

  it("keep the language of each tab's title, when it reads as one", () => {
    const state = startingState(
      {
        current: ID,
        tabs: [
          { id: ID, url: "/a", title: "Übersicht", locale: "de" },
          { id: OTHER, url: "/b", title: "Limits", locale: "<script>" },
        ],
      },
      "/a",
    );
    expect(state.tabs.map((t) => t.locale)).toEqual(["de", undefined]);
    expect(message(state).tabs.map((t) => t.locale)).toEqual(["de", undefined]);
  });
});

describe("the bridge between a window's tabs and the app", () => {
  let stop: () => void = () => undefined;
  afterEach(() => {
    stop();
    vi.useRealTimers();
  });

  function connect(...hrefs: string[]) {
    const store = createTabsStore(m.initialState(hrefs.map((href, n) => m.makeTab(href, { id: `${n}`.repeat(24) }))));
    const posted: TabsMessage[] = [];
    const copied: string[] = [];
    const bridge = connectBridge(store, (message) => posted.push(message as unknown as TabsMessage), { copyLink: (url) => copied.push(url) });
    stop = bridge.stop;
    const send = (detail: unknown) => window.dispatchEvent(new CustomEvent("kaeso:shell", { detail }));
    return { store, posted, copied, send };
  }

  it("posts the tabs at once and again on every change, never twice the same", async () => {
    const { store, posted } = connect("/a");
    expect(posted).toHaveLength(1);
    store.dispatch((s) => s);
    store.scrolled(0);
    await Promise.resolve();
    expect(posted).toHaveLength(1);
    store.scrolled(80);
    await Promise.resolve();
    expect(posted.at(-1)?.tabs[0]?.scroll).toBe(80);
  });

  it("opens ⌘T's tab at the end of the row and a link's right after the tab in front, behind it if asked", () => {
    const { store, send } = connect("/a", "/b");
    send({ type: "tab", action: "new" });
    expect(store.get().tabs.map((t) => m.tabHref(t))).toEqual(["/a", "/b", "/"]);
    store.dispatch((s) => m.select(s, at(s.tabs, 0).id));
    send({ type: "tab", action: "new", url: "/c", inFront: false });
    expect(store.get().tabs.map((t) => m.tabHref(t))).toEqual(["/a", "/c", "/b", "/"]);
    expect(store.get().current).toBe(at(store.get().tabs, 0).id);
  });

  it("takes the app's commands for tabs and ignores anything else", () => {
    const { store, copied, send } = connect("/a", "/b", "/c");
    send(null);
    send("tab");
    window.dispatchEvent(new Event("kaeso:shell"));
    send({ type: "tab", action: "duplicate" });
    expect(store.get().tabs.map((t) => m.tabHref(t))).toEqual(["/a", "/a", "/b", "/c"]);
    send({ type: "tab", action: "select", id: "2".repeat(24) });
    send({ type: "tab", action: "close-others" });
    expect(store.get().tabs.map((t) => m.tabHref(t))).toEqual(["/c"]);
    send({ type: "tab", action: "copy-link" });
    expect(copied).toEqual([`${window.location.origin}/c`]);
    send({ type: "tab", action: "nothing" });
    expect(store.get().tabs).toHaveLength(1);
  });

  it("moves the tab in front through its own history and opens a page of this console in it", async () => {
    const { store, send } = connect("/a");
    store.active().history.push("/sign-in");
    send({ type: "history", action: "back" });
    expect(store.get().tabs[0]?.index).toBe(0);
    send({ type: "history", action: "forward" });
    expect(store.get().tabs[0]?.index).toBe(1);
    send({ type: "history", action: "go", delta: 1.5 });
    send({ type: "history", action: "go", delta: 0 });
    expect(store.get().tabs[0]?.index).toBe(1);
    send({ type: "history", action: "open", url: "https://example.com/" });
    send({ type: "history", action: "open", url: "/setup" });
    await vi.waitFor(() => expect(m.tabHref(at(store.get().tabs, 0))).toBe("/setup"));
  });

  it("brings forward the tab that already shows a page the app opens", () => {
    const { store, send } = connect("/a", "/b");
    send({ type: "history", action: "open", url: "/b" });
    expect(store.get().current).toBe("1".repeat(24));
    expect(store.get().tabs.map((t) => m.tabHref(t))).toEqual(["/a", "/b"]);
  });

  it("opens a console link in a tab only with ⌘ or the middle button, never a download or another site", () => {
    const { store } = connect("/a");
    const link = (href: string, download = false) => {
      const a = document.createElement("a");
      a.href = href;
      a.textContent = " Limits ";
      if (download) a.setAttribute("download", "");
      document.body.append(a);
      return a;
    };
    const inside = link("/limits?view=all#top");
    inside.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, button: 0 }));
    link("/export.csv", true).dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, metaKey: true }));
    const elsewhere = link("https://example.com/docs");
    elsewhere.addEventListener("click", (e) => e.preventDefault());
    elsewhere.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true, metaKey: true }));
    document.body.dispatchEvent(new MouseEvent("auxclick", { bubbles: true, cancelable: true, button: 1 }));
    expect(store.get().tabs).toHaveLength(1);
    const opened = new MouseEvent("auxclick", { bubbles: true, cancelable: true, button: 1 });
    inside.dispatchEvent(opened);
    expect(opened.defaultPrevented).toBe(true);
    expect(store.get().tabs.map((t) => [m.tabHref(t), t.title])).toEqual([
      ["/a", ""],
      ["/limits?view=all#top", "Limits"],
    ]);
    document.body.replaceChildren();
  });

  it("keeps the scroll of the page in front's scroller once it stops", () => {
    vi.useFakeTimers();
    const { store } = connect("/a");
    const body = document.createElement("div");
    body.setAttribute("data-frame-body", "");
    const elsewhere = body.cloneNode() as HTMLElement;
    store.active().container.append(body);
    document.body.append(store.active().container, elsewhere);
    elsewhere.scrollTop = 50;
    elsewhere.dispatchEvent(new Event("scroll"));
    document.body.dispatchEvent(new Event("scroll"));
    body.scrollTop = 420;
    body.dispatchEvent(new Event("scroll"));
    vi.advanceTimersByTime(300);
    expect(store.get().tabs[0]?.scroll).toBe(420);
    document.body.replaceChildren();
  });
});
