import { describe, expect, it } from "vitest";
import { layBoard, planBoard, type BoardTile, type BoardWords, type PlacedBoard } from "./board";

const words: BoardWords = { width: (s, size = 14) => s.length * size * 0.56, write: (v) => `$${v.toFixed(2)}`, more: (n) => `${n} more` };
const MODELS = ["Claude Opus 5.6", "GPT-6.2 Sol", "Claude Haiku 5.5", "Text Embedding 3 Large", "GPT-6.1 Terra"];
// Numbers that repeat from run to run.
const series = (seed: number) => () => (seed = (seed * 16807) % 2147483647) / 2147483647;

function board(seed: number, tiles: number): BoardTile[] {
  const r = series(seed);
  return Array.from({ length: tiles }, (_, i) => {
    const fields = MODELS.slice(0, 1 + Math.floor(r() * MODELS.length)).map((label) => ({
      id: label,
      label,
      value: r() ** 3 * 100,
      now: r() < 0.2 ? 0 : r() ** 3 * 9,
    }));
    const of = (key: "value" | "now") => fields.reduce((a, f) => a + f[key], 0);
    return { id: `t${i}`, label: `Project ${i} ${"assistant".slice(0, Math.floor(r() * 9))}`, value: of("value"), now: of("now"), fields };
  });
}

function expectReadable(out: PlacedBoard, tiles: readonly BoardTile[]) {
  const by = new Map(tiles.map((t) => [t.id, t]));
  for (const t of out.tiles) {
    const tile = by.get(t.id)!;
    const [name, sum] = [words.width(tile.label), words.width(words.write(tile.now), t.two ? 20 : 14)];
    expect(t.two ? Math.max(name + 56, sum + 28) : name + sum + 68).toBeLessThanOrEqual(t.box.w + 0.01);
    for (const f of t.fields.slice(1)) {
      const label = !f.of ? f.id : f.of.length === 1 ? f.of[0]! : words.more(f.of.length);
      expect(words.width(label) + 24).toBeLessThanOrEqual(f.box.w + 0.01);
      expect(f.box.h).toBeGreaterThanOrEqual(28 - 0.01);
    }
  }
}

describe("where a board's tiles stand", () => {
  it("lets every tile and field say its name, on every board, width and step, and counts whatever can't", () => {
    for (let seed = 1; seed <= 24; seed++)
      for (const [w, h] of [
        [340, 0],
        [720, 440],
        [1080, 520],
        [1500, 700],
        [2100, 900],
      ] as const) {
        const tiles = board(seed * 7919, 1 + (seed % 9) * (seed % 5 === 0 ? 6 : 1));
        const plan = planBoard(words, tiles, w, h, w < 500);
        const period = tiles.map((t) => ({ ...t, now: t.value, fields: t.fields.map((f) => ({ ...f, now: f.value })) }));
        for (const now of [period, tiles]) {
          const out = layBoard(words, plan, now);
          if (out.tiles.length > 1) expectReadable(out, now);
          const seen = [...out.tiles.map((t) => t.id), ...out.folded];
          expect(new Set(seen).size).toBe(seen.length);
          expect(now.filter((t) => t.now > 0).every((t) => seen.includes(t.id))).toBe(true);
        }
      }
  });

  it("keeps which tile lies where while a step is pointed at", () => {
    const tiles = board(4242, 3).map((t) => ({ ...t, now: t.value / 30, fields: t.fields.map((f) => ({ ...f, now: f.value / 30 })) }));
    const period = tiles.map((t) => ({ ...t, now: t.value, fields: t.fields.map((f) => ({ ...f, now: f.value })) }));
    const plan = planBoard(words, tiles, 1080, 520, false);
    const [whole, step] = [layBoard(words, plan, period), layBoard(words, plan, tiles)];
    expect(step.tiles.map((t) => [t.id, Math.round(t.box.x), Math.round(t.box.y)])).toEqual(
      whole.tiles.map((t) => [t.id, Math.round(t.box.x), Math.round(t.box.y)]),
    );
  });

  it("keeps two tiles beside each other, their sums under the names once those have no room beside them, and folds none away", () => {
    const tiles = [
      { id: "a", label: "Research agent", value: 104, now: 104, fields: [{ id: "GPT-6.2 Sol", label: "GPT-6.2 Sol", value: 104, now: 104 }] },
      { id: "b", label: "Checkout assistant", value: 66, now: 66, fields: [{ id: "GPT-6.2 Sol", label: "GPT-6.2 Sol", value: 66, now: 66 }] },
    ];
    const heads = [1080, 900, 730, 640, 580].map((w) => {
      const { tiles: placed } = layBoard(words, planBoard(words, tiles, w, 420, false), tiles);
      expect(placed).toHaveLength(2);
      expect(placed[0]!.box.y).toBe(placed[1]!.box.y);
      return placed.map((t) => t.two);
    });
    expect(heads).toEqual([
      [false, false],
      [false, false],
      [false, false],
      [false, true],
      [false, true],
    ]);
  });

  it("gives forty alike twelve tiles at most and a line for the rest", () => {
    const tiles = Array.from({ length: 40 }, (_, i) => ({
      id: `p${i}`,
      label: `P${i}`,
      value: 1,
      now: 1,
      fields: [{ id: "GPT-6.2 Sol", label: "GPT-6.2 Sol", value: 1, now: 1 }],
    }));
    const out = layBoard(words, planBoard(words, tiles, 1500, 1200, false), tiles);
    expect(out.tiles.length).toBeGreaterThan(5);
    expect(out.tiles.length).toBeLessThanOrEqual(12);
    expect(out.tiles.length + out.folded.length).toBe(40);
  });

  // Each field as its label, what it is worth in the period, and what now.
  const made = (id: string, fields: readonly (readonly [string, number, number])[]): BoardTile => ({
    id,
    label: id,
    value: fields.reduce((a, [, value]) => a + value, 0),
    now: fields.reduce((a, [, , now]) => a + now, 0),
    fields: fields.map(([label, value, now]) => ({ id: label, label, value, now })),
  });
  const laid = (tiles: readonly BoardTile[], w: number, h: number) => layBoard(words, planBoard(words, tiles, w, h, false), tiles).tiles;

  it("counts joined fields in the foot once a step leaves their own too little room for its words", () => {
    const [wide] = laid(
      [
        made("P0", [
          ["Field nam", 15, 4],
          ["Field", 10, 1],
          ["Field na", 0, 9],
        ]),
        made("P1", [
          ["Field ", 11, 2],
          ["Field n", 70, 0],
          ["Fie", 1, 0],
          ["Fiel", 5, 0],
          ["Field nam", 71, 0],
        ]),
      ],
      468,
      418,
    );
    expect([wide?.fields.map((f) => f.id), wide?.foot]).toEqual([["Field nam"], ["Field"]]);
  });

  it("has a tile whose largest field has no room for its name stand whole, before it has tiles one over the other", () => {
    const tiles = [
      made("Claude Sonnet", [["Ada", 75, 75]]),
      made("GPT-6.2 Sol", [
        ["Somebody with a long name", 20, 20],
        ["Ben", 5, 5],
      ]),
    ];
    const [one, two] = laid(tiles, 640, 420);
    expect([one?.whole, two?.whole, two?.fields, two?.foot]).toEqual([false, true, [], ["Somebody with a long name", "Ben"]]);
    expect(two?.box.y).toBe(one?.box.y);
    expect(laid(tiles, 1400, 420).map((t) => t.whole)).toEqual([false, false]);
  });

  it("gives the tiles that are left at a step the room of one that steps aside", () => {
    const tiles = [made("P0", [["Field", 60, 60]]), made("P1", [["Field", 50, 40]]), made("P2", [["Field", 40, 0.01]])];
    const out = layBoard(words, planBoard(words, tiles, 900, 420, false), tiles);
    expect(out.folded).toEqual(["P2"]);
    expect(out.tiles.reduce((a, t) => a + (t.box.w + 8) * (t.box.h + 8), 0)).toBeCloseTo(908 * (420 - 52 + 8), 0);
  });

  it("has nothing to say about nothing", () => {
    expect(layBoard(words, planBoard(words, [], 1080, 520, false), [])).toEqual({ tiles: [], folded: [], height: 520 });
  });
});
