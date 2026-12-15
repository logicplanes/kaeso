import { afterEach, describe, expect, it, vi } from "vitest";
import * as m from "./model";
import { createTabsStore } from "./store";

const tab = (id: string, hrefs: string[], index = hrefs.length - 1, scroll = 0): m.Tab => ({
  id,
  title: "",
  busy: false,
  scroll,
  entries: hrefs.map((href) => ({ href, title: "" })),
  index,
});

const flush = () => new Promise<void>((resolve) => queueMicrotask(resolve));

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("the store of a window's tabs", () => {
  it("starts a tab's own history at its place in it, the first entry too", () => {
    const store = createTabsStore(m.initialState([tab("a", ["/one", "/two", "/three"], 0)]));
    expect(store.active().router.state.location.pathname).toBe("/one");
    expect(store.active().history.canGoBack()).toBe(false);
    expect(() => store.runtime("missing")).toThrow("no tab missing");
    expect(store.href("missing")).toBe("/");
  });

  it("tells the page whether its tab is in front, and where its tab's router is", () => {
    const store = createTabsStore(m.initialState([tab("a", ["/one"]), tab("b", ["/two"])]));
    const a = store.runtime("a").handle;
    expect([a.shown(), a.pathname()]).toEqual([true, "/one"]);
    store.dispatch((s) => m.select(s, "b"));
    expect(a.shown()).toBe(false);
  });

  it("names the routers of the pages it renders, so a change of language reaches the hidden ones too", () => {
    const store = createTabsStore(m.initialState([tab("a", ["/one"]), tab("b", ["/two"]), tab("c", ["/three"])]));
    store.dispatch((s) => m.select(s, "b"));
    expect(store.routers().map((r) => r.state.location.pathname)).toEqual(["/one", "/two"]);
  });

  it("takes a page's reports once its render is over, the busy ones until the last stops", async () => {
    const store = createTabsStore(m.initialState([tab("a", ["/one"])]));
    const { handle } = store.active();
    const first = {};
    const second = {};
    handle.working(first, true);
    handle.working(second, true);
    handle.report("API keys", "API keys · Northwind · Kaeso");
    expect(store.get().tabs[0]?.busy).toBe(false);
    await flush();
    expect(store.get().tabs[0]).toMatchObject({ busy: true, title: "API keys" });
    expect(document.title).toBe("API keys · Northwind · Kaeso");
    handle.working(first, false);
    await flush();
    expect(store.get().tabs[0]?.busy).toBe(true);
    handle.working(second, false);
    handle.report("API keys", "API keys · Checkout · Kaeso");
    await flush();
    expect(store.get().tabs[0]?.busy).toBe(false);
    expect(document.title).toBe("API keys · Checkout · Kaeso");
  });

  it("lets go of a tab's page once it is no longer kept, running the cleanups its hidden page left", async () => {
    const store = createTabsStore(m.initialState([tab("a", ["/one"]), tab("b", ["/two"])]));
    const a = store.runtime("a");
    const stop = vi.fn();
    const kept = {};
    a.handle.keep(kept, stop);
    a.handle.release(kept);
    a.handle.keep({}, stop);
    store.dispatch((s) => m.close(m.select(s, "b"), "a"));
    a.handle.report("Gone", "Gone · Kaeso");
    store.collect();
    expect(stop).toHaveBeenCalledOnce();
    await flush();
    expect(store.get().tabs.map((t) => t.title)).toEqual([""]);
    expect(() => store.runtime("a")).toThrow();
  });

  it("loads a tab opened behind another before its page renders, and opens tabs after a given one", async () => {
    const store = createTabsStore(m.initialState([tab("a", ["/one"]), tab("b", ["/two"])]));
    const behind = store.open("/sign-in", { inFront: false, title: "Sign in", after: "b" });
    expect(store.get().tabs.map((t) => t.id)).toEqual(["a", "b", behind]);
    expect(store.runtime(behind).ready).toBe(false);
    await vi.waitFor(() => expect(store.runtime(behind).ready).toBe(true));
    expect(store.get().current).toBe("a");
  });

  it("keeps the page's scroll as it moves and the scroll of a tab it leaves", () => {
    const store = createTabsStore(m.initialState([tab("a", ["/one"]), tab("b", ["/two"])]));
    store.scrolled(120.6);
    expect(store.get().tabs[0]?.scroll).toBe(121);
    const body = document.createElement("div");
    body.setAttribute("data-frame-body", "");
    body.scrollTop = 300;
    store.runtime("a").container.append(body);
    store.dispatch((s) => m.select(s, "b"));
    expect(store.get().tabs[0]?.scroll).toBe(300);
  });

  it("scrolls a tab back once its page is tall enough, and gives up after a while", async () => {
    vi.useFakeTimers();
    const store = createTabsStore(m.initialState([tab("a", ["/one"], 0, 640), tab("b", ["/two"])]));
    store.restoreScroll("b")();
    store.restoreScroll("missing")();
    const { container } = store.runtime("a");
    const body = document.createElement("div");
    body.setAttribute("data-frame-body", "");
    let height = 0;
    vi.spyOn(body, "scrollHeight", "get").mockImplementation(() => height);
    vi.spyOn(body, "clientHeight", "get").mockImplementation(() => 500);
    container.append(body);
    store.restoreScroll("a");
    body.append(document.createElement("p"));
    await vi.advanceTimersByTimeAsync(1);
    expect(body.scrollTop).toBe(0);
    height = 2000;
    body.append(document.createElement("p"));
    return vi
      .waitFor(() => expect(body.scrollTop).toBe(640))
      .then(() => {
        body.scrollTop = 0;
        store.restoreScroll("a")();
        expect(body.scrollTop).toBe(640);
        height = 0;
        body.scrollTop = 0;
        store.restoreScroll("a");
        vi.advanceTimersByTime(3000);
        height = 2000;
        body.append(document.createElement("p"));
        expect(body.scrollTop).toBe(0);
      });
  });
});
