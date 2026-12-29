import { cutTiles, placeFramed, placeTiles, stackTiles, type TileBox, type TileCut } from "./layout";

/** Between tiles, between fields, around a tile's fields, and the lines over and under them. */
export const GAP = 8;
export const SEAM = 4;
export const PAD = 8;
export const HEAD = 48;
export const FOOT = 32;
export const REST = 52;
/** From here on a field has two lines, its name over its figure. */
export const TALL = 84;
const LOW = 28;
const FRAME = HEAD + PAD + GAP;

// Smaller than this a tile or a field says too little to stand by itself.
const TILE = 21_000;
const FIELD = 9_500;
const MOST = 12;
// A narrow board is one column: this high for all its values, at most eight tiles, none lower than a line.
const COLUMN = 640;
const MOST_IN_COLUMN = 8;
const LEAST_IN_COLUMN = 44;
// So little may go uncounted where a tile has no room for a foot.
const HARDLY = 0.03;

export interface BoardPart {
  id: string;
  label: string;
  /** Its value in the whole period, which decides what stands and how it is cut. */
  value: number;
  /** Its value now: the period's, or a single step's. */
  now: number;
  /** Several counted together, which have no mark before their words. */
  unmarked?: true | undefined;
}
export interface BoardTile extends BoardPart {
  fields: readonly BoardPart[];
}

/** How wide words are, how a value is written, and what several together are called. */
export interface BoardWords {
  width: (words: string, size?: number) => number;
  write: (value: number) => string;
  more: (count: number) => string;
}

export interface PlacedField {
  id: string;
  box: TileBox;
  /** Which fields stand together in it, where it is what is left of a low tile. */
  of?: readonly string[] | undefined;
}
export interface PlacedTile {
  id: string;
  box: TileBox;
  fields: PlacedField[];
  /** The fields its foot counts. */
  foot: readonly string[];
}
export interface PlacedBoard {
  tiles: PlacedTile[];
  /** The tiles that stand together in the line under the board. */
  folded: readonly string[];
  height: number;
}

const TOGETHER = "\u0000together";
const sum = (values: readonly number[]) => values.reduce((a, v) => a + v, 0);
const inPeriod = (p: BoardPart) => p.value;
const atPresent = (p: BoardPart) => p.now;
type Worth = (p: BoardPart) => number;
const all = (parts: readonly BoardPart[], worth: Worth) => sum(parts.map(worth));

/** Whether a field has room for its name and its figure: on two lines, or on one where it is low. */
function speaks(words: BoardWords, part: BoardPart, value: number, box: TileBox): boolean {
  const [w, h] = [box.w - SEAM, box.h - SEAM];
  const [name, figure] = [words.width(part.label), words.width(words.write(value))];
  const marked = !part.unmarked;
  if (h > TALL) return Math.max(name + (marked ? 50 : 24), figure + 24) <= w;
  return h >= LOW && name + figure + (marked ? 62 : 36) <= w;
}

interface Inside {
  cut: TileCut | undefined;
  keep: readonly BoardPart[];
  lost: readonly BoardPart[];
  /** Whether the lost ones are a field of their own, as a low tile has no room for a foot. */
  together: boolean;
  /** Whether everything in it could say what it is. */
  ok: boolean;
}

const roomy = (h: number) => h >= 62;
const roomFor = (w: number, h: number, foot: boolean): TileBox => ({ x: 0, y: 0, w: w + SEAM, h: Math.max(0, h - (foot ? FOOT : 0)) + SEAM });
// One alone is always named: "1 more" says less than its name and takes hardly less room.
const togetherOf = (words: BoardWords, lost: readonly BoardPart[]): BoardPart => ({
  id: TOGETHER,
  ...(lost.length === 1 ? { label: lost[0]!.label } : { label: words.more(lost.length), unmarked: true as const }),
  value: all(lost, inPeriod),
  now: all(lost, atPresent),
});

/** The fields of a tile with `w` by `h` for them, by what they are worth in the period. */
function inside(words: BoardWords, fields: readonly BoardPart[], w: number, h: number): Inside {
  const live = fields.filter((f) => f.value > 0).sort((a, b) => b.value - a.value);
  const whole = all(live, inPeriod) || 1;
  let keep = live.filter((f, i) => i === 0 || (f.value / whole) * w * h >= FIELD);
  let lost = live.filter((f) => !keep.includes(f));
  const room = () => roomFor(w, h, lost.length > 0 && roomy(h));
  const cutOf = (parts: readonly BoardPart[]) =>
    cutTiles(
      parts.map((p) => ({
        key: p.id,
        value: p.value,
        needs: Math.max(words.width(p.label) + (p.unmarked ? 24 : 50), words.width(words.write(p.value)) + 70) + SEAM,
      })),
      room(),
    );
  const mute = (parts: readonly BoardPart[], cut: TileCut | undefined) => {
    const at = placeTiles(cut, (key) => parts.find((p) => p.id === key)!.value, room());
    return parts.filter((p) => !speaks(words, p, p.value, at.get(p.id)!));
  };
  let cut = cutOf(keep);
  for (let out = mute(keep, cut).at(-1); out && out !== keep[0]; out = mute(keep, cut).at(-1)) {
    const gone = out;
    keep = keep.filter((p) => p !== gone);
    lost = [...lost, gone];
    cut = cutOf(keep);
  }
  if (lost.length && !roomy(h)) {
    const both = [...keep, togetherOf(words, lost)];
    const other = cutOf(both);
    if (!mute(both, other).length) return { cut: other, keep, lost, together: true, ok: true };
  }
  return { cut, keep, lost, together: false, ok: !mute(keep, cut).length && (roomy(h) || all(lost, inPeriod) / whole < HARDLY) };
}

const smallest = (parts: readonly BoardPart[]) => parts.reduce((a, b) => (b.now < a.now ? b : a));

/** The same fields at what they are worth now: the cuts only move, and one without room for its name joins the others. */
function moved(words: BoardWords, plan: Inside, w: number, h: number): { fields: PlacedField[]; foot: readonly string[]; ok: boolean } {
  let keep = plan.keep.filter((p) => p.now > 0);
  let lost = plan.lost.filter((p) => p.now > 0);
  let together = plan.together && lost.length > 0;
  const place = () =>
    placeTiles(
      plan.cut,
      (key) => (key === TOGETHER ? (together ? all(lost, atPresent) : 0) : (keep.find((p) => p.id === key)?.now ?? 0)),
      roomFor(w, h, lost.length > 0 && !together && roomy(h)),
    );
  let at = place();
  const mute = () => keep.filter((p) => !speaks(words, p, p.now, at.get(p.id)!));
  for (let silent = mute(); silent.length && keep.length > 1; silent = mute()) {
    const out = smallest(silent);
    keep = keep.filter((p) => p !== out);
    lost = [...lost, out];
    if (roomy(h)) together = false;
    at = place();
  }
  if (together && !speaks(words, togetherOf(words, lost), all(lost, atPresent), at.get(TOGETHER)!)) {
    together = false;
    at = place();
  }
  const hardly = all(lost, atPresent) / (all(keep, atPresent) + all(lost, atPresent) || 1) < HARDLY;
  const boxOf = (key: string) => {
    const b = at.get(key)!;
    return { x: b.x, y: b.y, w: Math.max(0, b.w - SEAM), h: Math.max(0, b.h - SEAM) };
  };
  return {
    fields: [...keep.map((p) => ({ id: p.id, box: boxOf(p.id) })), ...(together ? [{ id: TOGETHER, box: boxOf(TOGETHER), of: lost.map((p) => p.id) }] : [])],
    foot: together || !roomy(h) ? [] : lost.map((p) => p.id),
    ok: !mute().length && (together || roomy(h) || !lost.length || hardly),
  };
}

const forFields = (b: TileBox) => [Math.max(0, b.w - GAP - 2 * PAD), Math.max(0, b.h - GAP - HEAD - PAD)] as const;
/** Room for a tile's name and sum in its head; in a column the sum may be as small as the name. */
const headed = (words: BoardWords, tile: BoardPart, value: number, w: number, narrow: boolean) =>
  words.width(tile.label) + words.width(words.write(value), narrow ? 14 : 20) + 76 <= w - GAP;

export interface BoardPlan {
  shown: readonly BoardTile[];
  folded: readonly BoardTile[];
  cut: TileCut | undefined;
  inner: ReadonlyMap<string, Inside>;
  narrow: boolean;
  w: number;
  h: number;
}

const stage = (w: number, h: number, folded: number): TileBox => ({ x: 0, y: 0, w: w + GAP, h: h - (folded ? REST : 0) + GAP });
const column = (tiles: readonly BoardTile[], worth: Worth, w: number) => {
  const by = new Map(tiles.map((t) => [t.id, worth(t)]));
  const live = tiles.filter((t) => worth(t) > 0).length;
  return stackTiles([...by.keys()], (key) => by.get(key)!, FRAME, { x: 0, y: 0, w: w + GAP, h: COLUMN + live * FRAME });
};

/** What the period decides: which tiles stand, and how the board and each of them is cut. It stays while one points at a step. */
export function planBoard(words: BoardWords, tiles: readonly BoardTile[], w: number, h: number, narrow: boolean): BoardPlan {
  const live = tiles.filter((t) => t.value > 0).sort((a, b) => b.value - a.value);
  const whole = all(live, inPeriod) || 1;
  const small = (t: BoardTile, i: number) =>
    narrow ? (t.value / whole) * COLUMN < LEAST_IN_COLUMN || i >= MOST_IN_COLUMN : (t.value / whole) * w * h < TILE || i >= MOST;
  let shown = live.filter((t, i) => i === 0 || !small(t, i));
  let folded = live.filter((t) => !shown.includes(t));
  for (;;) {
    const box = stage(w, h, folded.length);
    const keys = shown.map((t) => t.id);
    const by = new Map(shown.map((t) => [t.id, t.value]));
    const solve = (of: TileCut | undefined, value: (key: string) => number) => placeFramed(of, keys, value, (width) => width * FRAME, box);
    const parts = shown.map((t) => ({
      key: t.id,
      value: t.value,
      needs: words.width(t.label) + words.width(words.write(t.value), 20) + 86,
      tall: FRAME + (t.fields.length > 1 ? 66 : 40),
    }));
    const cut = narrow ? undefined : cutTiles(parts, box, solve);
    const at = narrow ? column(shown, inPeriod, w) : solve(cut, (key) => by.get(key)!);
    const inner = new Map(shown.map((t) => [t.id, inside(words, t.fields, ...forFields(at.get(t.id)!))]));
    const tight = shown.some((t) => !headed(words, t, t.value, at.get(t.id)!.w, narrow) || !inner.get(t.id)!.ok);
    const last = shown.at(-1);
    if (!tight || !last || shown.length < 2) return { shown, folded, cut, inner, narrow, w, h };
    folded = [last, ...folded];
    shown = shown.slice(0, -1);
  }
}

/** The board at what its tiles are worth now: the plan's cuts, moved. `tiles` are the plan's, with another `now`. */
export function layBoard(words: BoardWords, plan: BoardPlan, tiles: readonly BoardTile[]): PlacedBoard {
  const fresh = new Map(tiles.map((t) => [t.id, t]));
  const again = (t: BoardTile) => fresh.get(t.id)!;
  let shown = plan.shown.map(again).filter((t) => t.now > 0);
  let folded = plan.folded.map(again);
  for (;;) {
    const by = new Map(shown.map((t) => [t.id, t.now]));
    const keys = plan.shown.map((t) => t.id);
    const at = plan.narrow
      ? column(shown, atPresent, plan.w)
      : placeFramed(
          plan.cut,
          keys,
          (key) => by.get(key) ?? 0,
          (width) => width * FRAME,
          stage(plan.w, plan.h, folded.length),
        );
    const out = shown.map((tile) => {
      const now = new Map(tile.fields.map((f) => [f.id, f]));
      const { keep, lost, ...rest } = plan.inner.get(tile.id)!;
      const today = (p: BoardPart) => now.get(p.id)!;
      const box = at.get(tile.id)!;
      return { tile, box, in: moved(words, { ...rest, keep: keep.map(today), lost: lost.map(today) }, ...forFields(box)) };
    });
    if (shown.length > 1 && out.some((o) => !headed(words, o.tile, o.tile.now, o.box.w, plan.narrow) || !o.in.ok)) {
      const gone = smallest(shown) as BoardTile;
      shown = shown.filter((t) => t !== gone);
      folded = [gone, ...folded];
      continue;
    }
    const height = plan.narrow ? Math.max(0, sum(out.map((o) => o.box.h)) - GAP) + (folded.length ? REST : 0) : plan.h;
    return {
      tiles: out.map(({ tile, box, in: { fields, foot } }) => ({
        id: tile.id,
        box: { x: box.x, y: box.y, w: Math.max(0, box.w - GAP), h: Math.max(0, box.h - GAP) },
        fields,
        foot,
      })),
      folded: folded.map((t) => t.id),
      height,
    };
  }
}
