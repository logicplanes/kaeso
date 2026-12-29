import { describe, expect, it } from "vitest";
import { cutTiles, placeFramed, placeTiles, stackTiles, type TileBox } from "./layout";

const BOX: TileBox = { x: 0, y: 0, w: 1080, h: 520 };
// A month of an organization: two projects carry nearly everything, one hardly shows.
const COST: Record<string, number> = { research: 94.35, checkout: 66.54, search: 8.25, support: 1.78, tools: 0.02 };
const parts = (values: Record<string, number>, needs = 120) => Object.entries(values).map(([key, value]) => ({ key, value, needs }));
const area = (b: TileBox | undefined) => (b ? b.w * b.h : 0);
const value = (values: Record<string, number>) => (key: string) => values[key] ?? 0;
const total = (values: Record<string, number>) => Object.values(values).reduce((a, v) => a + v, 0);

function expectFilled(at: Map<string, TileBox>, box: TileBox) {
  expect([...at.values()].reduce((a, b) => a + area(b), 0)).toBeCloseTo(area(box), 3);
  for (const b of at.values()) {
    expect(b.x).toBeGreaterThanOrEqual(box.x - 0.001);
    expect(b.y).toBeGreaterThanOrEqual(box.y - 0.001);
    expect(b.x + b.w).toBeLessThanOrEqual(box.x + box.w + 0.001);
    expect(b.y + b.h).toBeLessThanOrEqual(box.y + box.h + 0.001);
  }
}

describe("the board of tiles", () => {
  it("gives every part exactly its share and leaves no room over", () => {
    const at = placeTiles(cutTiles(parts(COST), BOX), value(COST), BOX);
    expectFilled(at, BOX);
    for (const [key, v] of Object.entries(COST)) expect(area(at.get(key)) / area(BOX)).toBeCloseTo(v / total(COST), 6);
  });

  it("keeps its cuts for other values, so a day moves the tiles and reorders none", () => {
    const cut = cutTiles(parts(COST), BOX);
    const day = { research: 1, checkout: 6, search: 0, support: 2, tools: 0.5 };
    const at = placeTiles(cut, value(day), BOX);
    expectFilled(at, BOX);
    expect([...at.keys()]).toEqual([...placeTiles(cut, value(COST), BOX).keys()]);
    expect(area(at.get("search"))).toBe(0);
    expect(area(at.get("checkout")) / area(BOX)).toBeCloseTo(6 / 9.5, 6);
  });

  it("makes the insides true, not the frames around them", () => {
    const shown = { research: 94.35, checkout: 66.54, search: 28.25 };
    const keys = Object.keys(shown);
    const at = placeFramed(cutTiles(parts(shown), BOX), keys, value(shown), (w) => w * 64, BOX);
    expectFilled(at, BOX);
    const inside = (key: string) => at.get(key)!.w * (at.get(key)!.h - 64);
    const all = keys.reduce((a, key) => a + inside(key), 0);
    for (const key of keys) expect(inside(key) / all).toBeCloseTo(value(shown)(key) / total(shown), 2);
  });

  it("gives long names their room where a cut can", () => {
    const three = { a: 5, b: 4, c: 3 };
    const wide = placeTiles(cutTiles(parts(three, 330), BOX), value(three), BOX);
    for (const b of wide.values()) expect(b.w).toBeGreaterThanOrEqual(330);
  });

  it("stacks tiles on a narrow board, each as tall as its share and its frame", () => {
    const shown = { a: 3, b: 1, c: 0 };
    const at = stackTiles(Object.keys(shown), value(shown), 60, { x: 0, y: 0, w: 340, h: 520 });
    expect(at.get("a")).toEqual({ x: 0, y: 0, w: 340, h: 360 });
    expect(at.get("b")).toEqual({ x: 0, y: 360, w: 340, h: 160 });
    expect(at.get("c")).toMatchObject({ h: 0 });
  });

  it("has an answer for nothing, for one part and for parts that are nothing", () => {
    expect(cutTiles([], BOX)).toBeUndefined();
    expect(placeTiles(undefined, () => 1, BOX).size).toBe(0);
    expect(placeTiles(cutTiles(parts({ a: 3 }), BOX), () => 3, BOX).get("a")).toEqual(BOX);
    expect(cutTiles(parts({ a: 0 }), BOX)).toBeUndefined();
    expect(stackTiles([], () => 1, 60, BOX).size).toBe(0);
    expect(
      placeFramed(
        cutTiles(parts({ a: 3 }), BOX),
        ["a"],
        () => 0,
        () => 10,
        BOX,
      ).get("a"),
    ).toMatchObject({ w: 0 });
  });
});
