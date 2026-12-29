export interface TileBox {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** A part to place: how much it stands for, how wide its words are, and how tall it has to be to hold them. */
export interface TilePart {
  key: string;
  value: number;
  needs: number;
  tall?: number | undefined;
}

/** Parts side by side or one under the other, and what is left beside or under them, cut again. */
export interface TileCut {
  row: boolean;
  keys: string[];
  rest: TileCut | undefined;
}

type Way = { row: boolean; alone: boolean };

const sum = (values: readonly number[]) => values.reduce((a, v) => a + v, 0);

// Squarified: a strip along the shorter side takes parts for as long as that makes its worst one squarer. `ways` decide the
// first strips instead: which way they run, and whether their first part stands alone.
function cut(parts: readonly TilePart[], box: TileBox, ways: readonly Way[]): TileCut | undefined {
  const total = sum(parts.map((p) => p.value));
  if (!parts.length || total <= 0) return undefined;
  const areas = parts.map((p) => (p.value / total) * box.w * box.h);
  const [way, ...later] = ways;
  const row = way?.row ?? box.w < box.h;
  const side = Math.max(1, row ? box.w : box.h);
  const worst = (n: number) => {
    const strip = areas.slice(0, n);
    const all = sum(strip);
    return Math.max(...strip.map((a) => Math.max((side * side * a) / (all * all), (all * all) / (side * side * a))));
  };
  let n = 1;
  while (!way?.alone && n < parts.length && worst(n + 1) <= worst(n)) n++;
  const deep = sum(areas.slice(0, n)) / side;
  const left = row ? { x: 0, y: 0, w: box.w, h: Math.max(0, box.h - deep) } : { x: 0, y: 0, w: Math.max(0, box.w - deep), h: box.h };
  return { row, keys: parts.slice(0, n).map((p) => p.key), rest: cut(parts.slice(n), left, later) };
}

/** Where each part of a cut lies when it stands for `value`: the cut stays, so other values move the tiles without reordering them. */
export function placeTiles(of: TileCut | undefined, value: (key: string) => number, box: TileBox): Map<string, TileBox> {
  const out = new Map<string, TileBox>();
  const all = (c: TileCut | undefined): number => (c ? sum(c.keys.map(value)) + all(c.rest) : 0);
  let room = box;
  for (let c = of; c; c = c.rest) {
    const mine = sum(c.keys.map(value));
    const total = all(c);
    const deep = total > 0 ? mine / total : 0;
    const strip = c.row ? { ...room, h: room.h * deep } : { ...room, w: room.w * deep };
    let along = 0;
    for (const key of c.keys) {
      const part = mine > 0 ? value(key) / mine : 0;
      out.set(
        key,
        c.row
          ? { x: strip.x + strip.w * along, y: strip.y, w: strip.w * part, h: strip.h }
          : { x: strip.x, y: strip.y + strip.h * along, w: strip.w, h: strip.h * part },
      );
      along += part;
    }
    room = c.row ? { ...room, y: room.y + strip.h, h: room.h - strip.h } : { ...room, x: room.x + strip.w, w: room.w - strip.w };
  }
  return out;
}

const DECIDED = 3;
// A part as low as this still holds one line of words.
const LEAST = 32;

type Value = (key: string) => number;

/**
 * Of all ways to begin the cut, the one under which most parts have room for their words, and of those the calmest shapes.
 * `solve` says where a cut puts the parts, where that isn't simply their share, and `stacked` what it costs that they all lie one
 * over the other, which a board is to do only where the words leave no other way.
 */
export function cutTiles(
  parts: readonly TilePart[],
  box: TileBox,
  solve: (of: TileCut | undefined, value: Value) => Map<string, TileBox> = (of, value) => placeTiles(of, value, box),
  stacked = 0,
): TileCut | undefined {
  const list = parts.filter((p) => p.value > 0).sort((a, b) => b.value - a.value || a.key.localeCompare(b.key));
  const depth = Math.min(DECIDED, list.length);
  const values = new Map(list.map((p) => [p.key, p.value]));
  let best: TileCut | undefined;
  let least = Infinity;
  for (let bits = 0; bits < 1 << (depth * 2); bits++) {
    const ways = Array.from({ length: depth }, (_, k) => ({ row: !!(bits & (1 << (2 * k))), alone: !!(bits & (2 << (2 * k))) }));
    const tried = cut(list, box, ways);
    const at = solve(tried, (key) => values.get(key)!);
    const bad = sum(
      list.map((p) => {
        const r = at.get(p.key)!;
        const lack = p.needs / Math.max(1, r.w);
        const low = p.tall ?? LEAST;
        // Wider than high reads better than the other way round, for a tile holds words.
        const shape = Math.max((0.13 * r.w) / Math.max(1, r.h), (0.34 * r.h) / Math.max(1, r.w));
        return (lack > 1 ? 2 + lack : 0) + (r.h < low ? 3 + (4 * (low - r.h)) / low : 0) + shape;
      }),
    );
    const pile = list.length > 1 && list.every((p) => at.get(p.key)!.w >= box.w - 1);
    const costs = bad + (pile ? stacked : 0);
    if (costs < least) [least, best] = [costs, tried];
  }
  return best;
}

const ROUNDS = 10;

/**
 * Tiles whose insides are as large as their values. A tile needs room beside its inside, for the line with its name and its
 * edges (`frame`, by the tile's width), which would make a small one's inside too small: the tiles are given that much more, and
 * the board is cut again until the insides agree.
 */
export function placeFramed(
  of: TileCut | undefined,
  keys: readonly string[],
  value: (key: string) => number,
  frame: (width: number) => number,
  box: TileBox,
): Map<string, TileBox> {
  const total = sum(keys.map(value));
  let at = placeTiles(of, value, box);
  if (total <= 0) return at;
  for (let i = 0; i < ROUNDS; i++) {
    const extra = new Map(keys.map((key) => [key, value(key) > 0 ? frame(at.get(key)!.w) : 0]));
    const free = Math.max(1, box.w * box.h - sum([...extra.values()]));
    at = placeTiles(of, (key) => (value(key) / total) * free + extra.get(key)!, box);
  }
  return at;
}

/** Tiles one under the other, each as tall as its share, for a board too narrow to cut both ways. */
export function stackTiles(keys: readonly string[], value: (key: string) => number, frame: number, box: TileBox): Map<string, TileBox> {
  const total = sum(keys.map(value)) || 1;
  const body = Math.max(0, box.h - keys.filter((key) => value(key) > 0).length * frame);
  let y = box.y;
  return new Map(
    keys.map((key) => {
      const h = value(key) > 0 ? (value(key) / total) * body + frame : 0;
      const at = { x: box.x, y, w: box.w, h };
      y += h;
      return [key, at];
    }),
  );
}
