import { afterEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { LIST_KEY, READING_KEY, keepEntries, listPlaces, placeRendered, placesScript, readingPlaces, savePlaces, showCurrent } from "./places";

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  document.body.replaceChildren();
  sessionStorage.clear();
  listPlaces.clear();
  readingPlaces.clear();
  history.replaceState(null, "");
});

const box = (el: Element, top: number, height: number) => vi.spyOn(el, "getBoundingClientRect").mockImplementation(() => new DOMRect(0, top, 200, height));

/** A list from 60 to 460 whose current row stands at `row`, before a page. */
function draw(row: number | undefined) {
  document.body.innerHTML = `<nav><div data-docs-list=""><a href="/a">A</a>${row === undefined ? "" : '<a href="/b" aria-current="page">B</a>'}</div><footer></footer></nav><div data-frame-body=""></div>`;
  const list = document.querySelector<HTMLElement>("[data-docs-list]");
  const page = document.querySelector<HTMLElement>("[data-frame-body]");
  const current = document.querySelector('[aria-current="page"]');
  if (!list || !page) throw new Error("nothing was drawn");
  box(list, 60, 400);
  if (current && row !== undefined) box(current, row, 32);
  return { list, page };
}

describe("the current page's row", () => {
  it("comes to the middle of the list when it is out of sight, above or below", () => {
    const { list } = draw(1260);
    showCurrent(list);
    expect(list.scrollTop).toBe(1260 - 60 - 184);
    const above = draw(20);
    above.list.scrollTop = 500;
    showCurrent(above.list);
    expect(above.list.scrollTop).toBe(500 - 40 - 184);
  });

  it("moves nothing when it can be seen, or when the list has none", () => {
    for (const row of [60, 428, undefined]) {
      const { list } = draw(row);
      list.scrollTop = 30;
      showCurrent(list);
      expect(list.scrollTop).toBe(30);
    }
  });
});

describe("the rendered page", () => {
  const frames: FrameRequestCallback[] = [];
  const run = () => {
    vi.stubGlobal("requestAnimationFrame", (frame: FrameRequestCallback) => frames.push(frame));
    placeRendered(window, LIST_KEY, READING_KEY);
    frames.splice(0).forEach((frame) => frame(0));
  };

  it("stands where it was left, in the first frame that has it", () => {
    listPlaces.set("beside", 120);
    readingPlaces.set("k1", 640);
    savePlaces();
    history.replaceState({ __TSR_key: "k1" }, "");
    const { list, page } = draw(100);
    run();
    expect(list.scrollTop).toBe(120);
    expect(page.scrollTop).toBe(640);
  });

  it("brings the current page's row into the middle, and starts a new page at its top", () => {
    const { list, page } = draw(1260);
    run();
    expect(list.scrollTop).toBe(1016);
    expect(page.scrollTop).toBe(0);
  });

  it("waits for the parts that are still being read in", () => {
    readingPlaces.set("k1", 640);
    savePlaces();
    history.replaceState({ __TSR_key: "k1" }, "");
    const state = vi.spyOn(document, "readyState", "get").mockReturnValue("loading");
    run();
    const { list, page } = draw(1260);
    frames.splice(0).forEach((frame) => frame(0));
    expect(list.scrollTop).toBe(1016);
    expect(page.scrollTop).toBe(0);
    list.scrollTop = 40;
    state.mockReturnValue("interactive");
    frames.splice(0).forEach((frame) => frame(0));
    expect(list.scrollTop, "placed once, then it is the reader's").toBe(40);
    expect(page.scrollTop).toBe(640);
  });

  it("is a script of its own, which works without storage", () => {
    expect(placesScript).toContain(JSON.stringify(READING_KEY));
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    expect(savePlaces).not.toThrow();
    const { list } = draw(1260);
    run();
    expect(list.scrollTop).toBe(1016);
  });
});

it("remembers the last hundred pages", () => {
  for (let i = 0; i < 130; i++) readingPlaces.set(`k${i}`, i + 1);
  savePlaces();
  const kept = Object.keys(JSON.parse(sessionStorage.getItem(READING_KEY) ?? "{}") as object);
  expect(kept).toHaveLength(100);
  expect(kept.at(-1)).toBe("k129");
});

it("gives every entry of the history a name of its own, so that it is found again", () => {
  keepEntries();
  onTestFinished(() => {
    history.scrollRestoration = "auto";
  });
  history.replaceState(null, "");
  window.dispatchEvent(new PopStateEvent("popstate"));
  const { __TSR_key: name } = history.state as { __TSR_key: string };
  expect(name).toMatch(/\w+/);
  window.dispatchEvent(new PopStateEvent("popstate"));
  expect(history.state).toMatchObject({ __TSR_key: name });
  expect(history.scrollRestoration).toBe("manual");
});
