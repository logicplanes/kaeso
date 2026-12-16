import { describe, expect, it } from "vitest";
import * as m from "./model";
import { at } from "~/test/defined";

const tab = (id: string, href = `/${id}`) => m.makeTab(href, { id });
const ids = (s: m.TabsState) => s.tabs.map((t) => t.id);
const start = (...names: string[]) => m.initialState(names.map((n) => tab(n)));

describe("a window's tabs", () => {
  it("opens a tab right after the one in front, in front or behind it", () => {
    const s = m.open(start("a", "b"), tab("c"));
    expect(ids(s)).toEqual(["a", "c", "b"]);
    expect(s.current).toBe("c");
    const behind = m.open(s, tab("d"), { inFront: false });
    expect(ids(behind)).toEqual(["a", "c", "d", "b"]);
    expect(behind.current).toBe("c");
    expect(behind.mounted).toContain("d");
  });

  it("opens a tab of its own at the end of the row, where + stands", () => {
    const s = m.open(start("a", "b", "c"), tab("d"), { atEnd: true });
    expect(ids(s)).toEqual(["a", "b", "c", "d"]);
    expect(s.current).toBe("d");
  });

  it("closes the tab in front to the one after it, or the one before at the end, and never the last tab", () => {
    let s = m.select(start("a", "b", "c"), "b");
    s = m.close(s, "b");
    expect([ids(s), s.current]).toEqual([["a", "c"], "c"]);
    s = m.close(s, "c");
    expect([ids(s), s.current]).toEqual([["a"], "a"]);
    expect(m.close(s, "a")).toBe(s);
  });

  it("brings closed tabs back at their places, the last closed first", () => {
    let s = m.close(m.close(start("a", "b", "c"), "b"), "a");
    s = m.reopen(s);
    expect([ids(s), s.current]).toEqual([["a", "c"], "a"]);
    s = m.reopen(s);
    expect(ids(s)).toEqual(["a", "b", "c"]);
    expect(m.reopen(s)).toBe(s);
  });

  it("closes the others, duplicates a tab with its history and moves a tab", () => {
    expect(ids(m.closeOthers(start("a", "b", "c"), "b"))).toEqual(["b"]);
    const copy = m.duplicate(m.navigated(start("a"), "a", { type: "PUSH", href: "/next" }), "a");
    const added = at(copy.tabs, 1);
    expect(added.id).not.toBe("a");
    expect(added.entries.map((e) => e.href)).toEqual(["/a", "/next"]);
    expect(copy.current).toBe(added.id);
    expect(ids(m.move(start("a", "b", "c"), "a", 2))).toEqual(["b", "c", "a"]);
    expect(ids(m.move(start("a", "b", "c"), "c", 0))).toEqual(["c", "a", "b"]);
  });

  it("chooses a tab by number, ⌘9 the last, and steps around the row", () => {
    const s = start("a", "b", "c");
    expect(m.selectNumber(s, 2).current).toBe("b");
    expect(m.selectNumber(s, 9).current).toBe("c");
    expect(m.selectNumber(s, 5)).toBe(s);
    expect(m.step(s, -1).current).toBe("c");
    expect(m.step(m.step(s, 1), 1).current).toBe("c");
  });

  it("keeps at most eight pages rendered, letting go of the one shown longest ago", () => {
    let s = start("t0", "t1", "t2", "t3", "t4", "t5", "t6", "t7", "t8");
    for (let i = 1; i <= 8; i += 1) s = m.select(s, `t${i}`);
    expect(s.mounted).toHaveLength(m.MOUNTED);
    expect(s.mounted).not.toContain("t0");
    s = m.select(s, "t0");
    expect(s.mounted.at(-1)).toBe("t0");
    expect(s.mounted).not.toContain("t1");
  });

  it("keeps each tab's own history as its router moves", () => {
    let s = start("a");
    s = m.navigated(s, "a", { type: "PUSH", href: "/b" });
    s = m.navigated(s, "a", { type: "PUSH", href: "/c" });
    s = m.navigated(s, "a", { type: "MOVE", index: 0 });
    expect(s.tabs[0]).toMatchObject({ index: 0, entries: [{ href: "/a" }, { href: "/b" }, { href: "/c" }] });
    s = m.navigated(s, "a", { type: "PUSH", href: "/d" });
    expect(s.tabs[0]?.entries.map((e) => e.href)).toEqual(["/a", "/d"]);
    s = m.navigated(s, "a", { type: "REPLACE", href: "/d?x=1" });
    expect(m.tabHref(at(s.tabs, 0))).toBe("/d?x=1");
  });

  it("names a tab and its place in the history after its page, and lists the pages visited", () => {
    let s = start("a");
    s = m.reported(s, "a", { title: "API keys" });
    s = m.navigated(s, "a", { type: "PUSH", href: "/b" });
    s = m.reported(s, "a", { title: "Limits" });
    expect(s.tabs[0]).toMatchObject({ title: "Limits", entries: [{ title: "API keys" }, { title: "Limits" }] });
    expect(s.visited.map((v) => v.title)).toEqual(["Limits", "API keys"]);
    s = m.navigated(s, "a", { type: "MOVE", index: 0 });
    expect(s.tabs[0]?.title).toBe("API keys");
    s = m.reported(s, "a", { title: "API keys" });
    expect(s.visited.map((v) => v.title)).toEqual(["API keys", "Limits"]);
    expect(m.reported(s, "a", { title: "API keys" })).toBe(s);
  });

  it("keeps the language of a tab's title, the one the window opens in for tabs brought back", () => {
    let s = m.titledIn(start("a", "b"), "en");
    expect(s.tabs.map((t) => t.locale)).toEqual(["en", "en"]);
    expect(m.titledIn(s, "de")).toBe(s);
    s = m.reported(s, "a", { title: "API-Schlüssel", locale: "de" });
    expect(s.tabs.map((t) => [t.title, t.locale])).toEqual([
      ["API-Schlüssel", "de"],
      ["", "en"],
    ]);
    const mixed = m.titledIn(m.reported(start("a", "b"), "a", { title: "Keys", locale: "en" }), "de");
    expect(mixed.tabs.map((t) => t.locale)).toEqual(["en", "de"]);
  });

  it("forgets a tab's scroll when it moves to another page, and holds busy and scroll per tab", () => {
    let s = m.scrolled(start("a", "b"), "a", 320);
    expect(s.tabs[0]?.scroll).toBe(320);
    s = m.busy(s, "b", true);
    expect(s.tabs.map((t) => t.busy)).toEqual([false, true]);
    s = m.navigated(s, "a", { type: "PUSH", href: "/next" });
    expect(s.tabs[0]?.scroll).toBe(0);
  });
});

describe("a window's tabs, asked about tabs they don't have", () => {
  it("leave the window as it is", () => {
    const s = start("a", "b");
    expect(m.select(s, "x")).toBe(s);
    expect(m.close(s, "x")).toBe(s);
    expect(m.duplicate(s, "x")).toBe(s);
    expect(m.move(s, "x", 0)).toBe(s);
    expect(m.move(s, "a", 0)).toBe(s);
    expect(m.selectNumber(s, 5)).toBe(s);
    expect(m.reported(s, "x", { title: "Limits" })).toBe(s);
    expect(m.busy(s, "a", false)).toBe(s);
    expect(m.navigated(s, "a", { type: "REPLACE", href: "/a" })).toBe(s);
    expect(m.navigated(s, "a", { type: "MOVE", index: 0 })).toBe(s);
    expect(ids(m.open(s, tab("c"), { after: "x" }))).toEqual(["a", "b", "c"]);
    expect(m.tabHref({ ...tab("a"), entries: [] })).toBe("/");
    expect(() => m.initialState([])).toThrow();
  });

  it("keep a tab opened behind and the one in front rendered when too many are", () => {
    let s = start("t0");
    for (let i = 1; i <= m.MOUNTED + 1; i += 1) s = m.open(s, tab(`t${i}`), { inFront: false });
    expect(s.mounted).toHaveLength(m.MOUNTED);
    expect(s.mounted).toContain("t0");
    expect(s.mounted[0]).toBe(`t${m.MOUNTED + 1}`);
  });
});
