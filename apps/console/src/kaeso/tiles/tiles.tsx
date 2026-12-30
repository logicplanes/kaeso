import { useEffect, useEffectEvent, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { Icon, icons } from "@logicplanes/kaeso-ui";
import { joinClauses, joinList } from "~/format/labels";
import { t } from "~/i18n";
import { FOOT, HEAD, HEAD_OF_TWO, PAD, TALL, layBoard, planBoard, type BoardTile, type BoardWords, type PlacedTile } from "./board";
import { AREA, colorsOf, FULL, LINE, names, ON_FULL, useRoom } from "./drawing";
import type { TileBox } from "./layout";
import { useWordWidth, wide } from "./word-width";

export interface TileField {
  id: string;
  label: string;
  mark?: ReactNode | undefined;
  value: number;
  now?: number | undefined;
  change?: string | undefined;
  /** `lead` grew most beyond the pace of the whole and is filled; `behind` fell far behind it and is hollow. */
  tone?: "lead" | "behind" | undefined;
  course?: readonly number[] | undefined;
  /** Stands there but leads nowhere, such as everything that isn't listed. */
  still?: boolean | undefined;
}

export interface TileGroup extends TileField {
  fields: readonly TileField[];
}

export interface TilesProps {
  tiles: readonly TileGroup[];
  formatValue: (v: number) => string;
  /** The tile that takes the whole board, or `TILES_REST` for those that are too small to stand beside the others. */
  open?: string | null | undefined;
  onOpen?: ((id: string) => void) | undefined;
  onOpenField?: ((tile: string, field: string) => void) | undefined;
  /** Shows every tile there is, for the small ones that don't all fit even among themselves. */
  onAll?: (() => void) | undefined;
  /** Which tiles stand together in the line under the board, whenever that changes. */
  onFold?: ((ids: readonly string[]) => void) | undefined;
  /** The step of every course that is pointed at; the changes and tones, which speak of the whole period, step back meanwhile. */
  at?: number | null | undefined;
  /** Whether the last step of every course still counts. */
  running?: boolean | undefined;
  worse?: boolean | undefined;
  "aria-label": string;
  className?: string | undefined;
}

/** No id of a tile: none begins with this character. */
export const TILES_REST = "\0rest";

const NARROW = 500;
// How long what a person did may still change the board's height, in milliseconds.
const GLIDE = 600;

const sum = (values: readonly number[]) => values.reduce((a, v) => a + v, 0);
const nowOf = (f: TileField) => f.now ?? f.value;
type Format = (v: number) => string;
const more = (count: number) => t("kaeso.tiles.more", "{count, plural, other {# more}}", { count });

interface Drawn {
  line: string;
  area: string;
  soft: number;
}
const USUAL: Drawn = { line: LINE, area: AREA, soft: 1 };
/** On a filled field or tile. */
const ON_IT: Drawn = { line: ON_FULL, area: ON_FULL, soft: 0.24 };

const standing = (tiles: readonly TileGroup[]): BoardTile[] =>
  tiles.map((t) => ({
    id: t.id,
    label: t.label,
    value: t.value,
    now: nowOf(t),
    fields: t.fields.map((f) => ({ id: f.id, label: f.label, value: f.value, now: nowOf(f) })),
  }));

/** Several fields as one, with their true sum and no change of its own. */
const together = (fields: readonly TileField[], label: string): TileField => ({
  id: label,
  label,
  value: sum(fields.map((f) => f.value)),
  now: sum(fields.map(nowOf)),
});

const STROKE = 1.5;

const toneOf = (tone: TileField["tone"]): CSSProperties | undefined =>
  tone === "lead" ? { background: FULL } : tone === "behind" ? { background: "var(--k-bg)", boxShadow: "inset 0 0 0 1px var(--k-fill-3)" } : undefined;

/**
 * A field's own steps as a skyline that fills it, as high as its own best step: a clear line over the same colour, soft, and nothing
 * where nothing was. The step still running is a faint plate, as the line would show it as a fall.
 */
function Skyline({
  course,
  at,
  running,
  line,
  area,
  soft,
  width,
  height,
  end,
  over = 0,
}: {
  course: readonly number[];
  at: number | null;
  running: boolean;
  line: string;
  area: string;
  soft: number;
  width: number;
  height: number;
  end?: boolean | undefined;
  /** How far over its tile's foot it stands. */
  over?: number | undefined;
}) {
  const whole = running && course.length > 1 ? course.slice(0, -1) : course;
  // Where only the running step has anything, as on the first day, it is the best one.
  const most = Math.max(...whole, 0) || course.at(-1) || 1;
  const x = (i: number) => Math.round((i / course.length) * width);
  // A step with nothing lies out of sight under the foot, or the line would underscore it.
  const y = (v: number) => (v > 0 ? Math.round(height - (Math.min(v, most) / most) * (height - 2)) + 0.5 : height + 2);
  const top = whole.map((v, i) => `${i ? "L" : "M"}${x(i)} ${y(v)}H${x(i + 1)}`).join("");
  const step = (i: number) => ({ x: x(i), y: y(course[i]!), width: Math.max(2, x(i + 1) - x(i)), height });
  const last = course.length - 1;
  return (
    <svg width={width} height={height} className={names("absolute block", end ? "right-0" : "left-0")} style={{ bottom: over }} aria-hidden data-course="">
      <path d={`${top}V${height + 2}H0Z`} fill={area} opacity={at === null ? soft : soft * 0.55} />
      <path d={top} fill="none" stroke={line} strokeWidth={STROKE} opacity={at === null ? 1 : 0.45} />
      {whole !== course && at !== last && !!course[last] && <rect {...step(last)} fill={area} opacity={soft / 2} />}
      {at !== null && !!course[at] && <rect {...step(at)} fill={line} />}
    </svg>
  );
}

function Field({
  field,
  box,
  format,
  at,
  running,
  onOpen,
}: {
  field: TileField;
  box: TileBox;
  format: Format;
  at: number | null;
  running: boolean;
  onOpen?: (() => void) | undefined;
}) {
  const { w, h } = box;
  const value = format(nowOf(field));
  const change = at === null ? (field.change ?? "") : "";
  const tall = h > TALL;
  const beside = w - (tall ? Math.max(wide(field.label) + 48, wide(value + change) + 30) : wide(field.label + value + change) + 82) - 16;
  const tone = at === null ? toneOf(field.tone) : undefined;
  const drawn = tone && field.tone === "lead" ? ON_IT : USUAL;
  // The second grey is too faint on a full field.
  const quiet = tone && field.tone === "lead" ? undefined : "text-fg-secondary";
  const course = field.course?.length ? field.course : undefined;
  const body = (
    <>
      {course && h > 128 && w > 96 && <Skyline course={course} at={at} running={running} {...drawn} width={w} height={h - 72} />}
      {course && !(h > 128 && w > 96) && h > 36 && beside > 140 && (
        <Skyline course={course} at={at} running={running} {...drawn} width={Math.min(beside, Math.round(w * 0.56))} height={h - 12} end />
      )}
      {tall && (
        <span className="absolute top-12 right-12 left-12 flex flex-col gap-4 text-body whitespace-nowrap">
          <span className="flex min-w-0 items-center gap-6">
            {field.mark}
            <span className="truncate">{field.label}</span>
          </span>
          <span className="flex items-baseline gap-8 tabular">
            {value}
            {change && wide(value + change) + 30 < w && <span className={quiet}>{change}</span>}
          </span>
        </span>
      )}
      {!tall && (
        <span className="absolute inset-y-0 right-12 left-12 flex items-center gap-8 text-body whitespace-nowrap">
          {field.mark}
          <span>{field.label}</span>
          <span className="tabular">{value}</span>
          {change && wide(field.label + value + change) + 82 < w && <span className={names("tabular", quiet)}>{change}</span>}
        </span>
      )}
    </>
  );
  const shape = "absolute block overflow-hidden rounded-well bg-fill-2 text-left text-fg tile-motion";
  const style = { left: box.x, top: box.y, width: w, height: h, ...tone };
  return onOpen ? (
    <button
      type="button"
      className={names(shape, "group/row cursor-pointer focus-ring-inset")}
      style={style}
      aria-label={joinClauses(field.label, value)}
      onClick={onOpen}
    >
      {body}
      <Icon icon={icons.chevronRight} size="sm" className="absolute top-12 right-12 opacity-0 opacity-motion group-hover/row:opacity-100" />
    </button>
  ) : (
    <span className={shape} style={style}>
      {body}
    </span>
  );
}

function Tile({
  tile,
  at: placed,
  state,
  format,
  step,
  running,
  onOpen,
  onOpenField,
}: {
  tile: TileGroup;
  at: PlacedTile | undefined;
  state: "among" | "open" | "away";
  format: Format;
  step: number | null;
  running: boolean;
  onOpen?: (() => void) | undefined;
  onOpenField?: ((field: string) => void) | undefined;
}) {
  // One that steps aside fades where it stood.
  const [last, setLast] = useState(placed);
  if (placed && placed !== last) setLast(placed);
  const here = placed ?? last;
  if (!here) return null;
  const gone = state === "away" || !placed;
  const { box, two, whole } = here;
  const top = two ? HEAD_OF_TWO : HEAD;
  const by = new Map(tile.fields.map((f) => [f.id, f]));
  // A tile that stepped aside keeps its place of before, whose fields it may not have any more.
  const of = (ids: readonly string[]) => ids.flatMap((id) => by.get(id) ?? []);
  const value = format(nowOf(tile));
  const change = step === null ? (tile.change ?? "") : "";
  // One that stands without fields carries its own course and tone.
  const tone = whole && step === null ? toneOf(tile.tone) : undefined;
  const leads = !!tone && tile.tone === "lead";
  const drawn = leads ? ON_IT : USUAL;
  const head = wide(tile.label) + wide(value, 20);
  // Beside the name only what fits is said; under it the comparison follows the sum.
  const changed = change && (two ? wide(value, 20) + wide(change) + 36 : head + wide(change) + 84) < box.w && (
    <span className={names("tabular", !leads && "text-fg-secondary")}>{change}</span>
  );
  const foot = of(here.foot);
  const under = whole && foot.length ? FOOT + PAD : 0;
  const only = foot.length === 1 && wide(foot[0]!.label, 13) + wide(format(nowOf(foot[0]!)), 13) + 60 < box.w ? foot[0] : undefined;
  return (
    <section
      aria-label={tile.label}
      aria-hidden={gone || undefined}
      data-open={state === "open" || undefined}
      className={names("absolute overflow-hidden rounded-panel bg-fill-1 tile-motion", gone && "invisible opacity-0", state === "open" && "z-10")}
      style={{ left: box.x, top: box.y, width: box.w, height: box.h, ...tone }}
    >
      {whole && !!tile.course?.length && box.h > top + under + 24 && (
        <Skyline course={tile.course} at={step} running={running} {...drawn} width={box.w} height={box.h - top - PAD - under} over={under} />
      )}
      <h3 className={names("absolute inset-x-0 top-0 flex items-center gap-x-8 px-14 text-body whitespace-nowrap text-fg", two ? "flex-wrap pt-14" : "h-48")}>
        {tile.mark}
        <span className="min-w-0 flex-1 truncate text-left font-medium">{tile.label}</span>
        {two && <span className="h-2 w-full" />}
        {!two && changed}
        <span className={names("font-medium tabular", two || head + 76 <= box.w ? "text-title" : "text-body")}>{value}</span>
        {two && changed}
      </h3>
      <div className="absolute" style={{ left: PAD, top, width: Math.max(0, box.w - 2 * PAD), height: Math.max(0, box.h - top - PAD) }}>
        {/* In an order that never changes, so a field that moves is the same element where it was and where it goes. */}
        {[...here.fields]
          .sort((a, b) => a.id.localeCompare(b.id))
          .map((f) => {
            const alone = f.of?.length === 1 ? f.of[0]! : f.id;
            const field = f.of && f.of.length > 1 ? together(of(f.of), more(f.of.length)) : by.get(alone);
            return (
              field && (
                <Field
                  key={f.id}
                  field={field}
                  box={f.box}
                  format={format}
                  at={step}
                  running={running}
                  onOpen={state === "open" && onOpenField && by.has(alone) && !field.still ? () => onOpenField(alone) : undefined}
                />
              )
            );
          })}
        {foot.length > 0 && (
          <p className="absolute inset-x-0 bottom-0 flex h-28 items-center gap-6 px-6 text-small whitespace-nowrap text-fg-secondary">
            {only ? (
              <>
                {only.mark}
                <span>{only.label}</span>
              </>
            ) : whole ? (
              t("kaeso.tiles.parts", "Split into {count}", { count: foot.length })
            ) : (
              more(foot.length)
            )}
            {!whole && <span className="ms-auto text-fg tabular">{format(sum(foot.map(nowOf)))}</span>}
          </p>
        )}
      </div>
      {state === "among" && onOpen && (
        <button
          type="button"
          aria-label={joinClauses(tile.label, value, change)}
          className="absolute inset-0 cursor-pointer rounded-panel transition-control hover:bg-fill-over-1 focus-ring-inset"
          onClick={onOpen}
        />
      )}
    </section>
  );
}

/** What is too small to stand beside the others, as one line with their marks, their names where all of them fit, and their sum. */
function Rest({ tiles, width, format, onOpen }: { tiles: readonly TileGroup[]; width: number; format: Format; onOpen?: (() => void) | undefined }) {
  const count = more(tiles.length);
  const value = format(sum(tiles.map(nowOf)));
  // One that is gone and has no mark of its own comes last.
  const listed = [...tiles].sort((a, b) => Number(!a.mark) - Number(!b.mark));
  const marks = listed.filter((x) => x.mark).slice(0, 5);
  const room = width - 28 - marks.length * 30 - (tiles.length > 1 ? wide(count) + 20 : 10) - wide(value) - 50;
  // All of them or none: a few would read as if they were all.
  const every = joinList(listed.map((x) => x.label));
  const said = tiles.length === 1 || wide(every) <= room ? every : "";
  const only = tiles.length === 1;
  return (
    <button
      type="button"
      onClick={onOpen}
      disabled={!onOpen}
      className={names(
        "absolute inset-x-0 bottom-0 flex h-44 items-center gap-10 rounded-panel bg-fill-1 px-14 text-body whitespace-nowrap text-fg transition-control focus-ring-inset",
        onOpen && "cursor-pointer hover:bg-fill-2",
      )}
    >
      {/* As far apart as the space the marks' owners ask for. */}
      <span className="flex shrink-0 gap-10">
        {marks.map((m) => (
          <span key={m.id} className="contents">
            {m.mark}
          </span>
        ))}
      </span>
      {!only && <span className="font-medium">{count}</span>}
      <span className={names("min-w-0 flex-1 truncate text-left", !only && "text-fg-secondary")}>{said}</span>
      <span className="tabular">{value}</span>
      {onOpen && <Icon icon={icons.chevronRight} size="sm" className="text-fg-secondary" />}
    </button>
  );
}

/** A board whose tiles are as large as what they stand for, each cut into fields the same way. */
export function Tiles({
  tiles,
  formatValue,
  open = null,
  onOpen,
  onOpenField,
  onAll,
  onFold,
  at = null,
  running = false,
  worse = false,
  className,
  "aria-label": ariaLabel,
}: TilesProps) {
  const [measure, { width, height }] = useRoom<HTMLDivElement>();
  const ground = useRef<HTMLDivElement>(null);
  // Before its width is known it takes all its room, or it would be measured without a height and grow into it afterwards.
  const narrow = width > 0 && width < NARROW;
  const wordWidth = useWordWidth();
  const words = useMemo<BoardWords>(() => ({ width: wordWidth, write: formatValue, more }), [formatValue, wordWidth]);
  const now = useMemo(() => standing(tiles), [tiles]);
  // The values of the period decide which tiles stand and how they are cut, so pointing at a step, which changes only what counts
  // now, plans nothing anew.
  const period = JSON.stringify(standing(tiles.map((x) => ({ ...x, now: x.value, fields: x.fields.map((f) => ({ ...f, now: f.value })) }))));
  const whole = useMemo(() => JSON.parse(period) as BoardTile[], [period]);
  const plan = useMemo(() => (width > 0 ? planBoard(words, whole, width, height, narrow) : undefined), [words, whole, width, height, narrow]);
  const small = plan && JSON.stringify(plan.folded.map((x) => x.id));
  const tell = useEffectEvent((ids: string) => onFold?.(JSON.parse(ids) as string[]));
  useEffect(() => {
    if (small !== undefined) tell(small);
  }, [small]);
  const inRest = open === TILES_REST && !!plan && plan.folded.length > 0;
  const one = !inRest && open !== null ? whole.find((x) => x.id === open && x.value > 0) : undefined;
  const within = useMemo(() => {
    const some = inRest ? plan?.folded : one ? [one] : undefined;
    return plan && some ? planBoard(words, some, width, height, narrow) : plan;
  }, [plan, inRest, one, words, width, height, narrow]);
  const board = useMemo(() => within && layBoard(words, within, now), [within, words, now]);
  const placed = new Map(board?.tiles.map((x) => [x.id, x]));
  const folded = one ? [] : (board?.folded ?? []).map((id) => tiles.find((x) => x.id === id)!);
  const [alone] = folded;
  const onRest =
    !onOpen || !alone || (folded.length === 1 && alone.still)
      ? undefined
      : folded.length === 1
        ? () => onOpen(alone.id)
        : inRest
          ? onAll
          : () => onOpen(TILES_REST);
  // Tiles glide after what a person does. In a new room, or with words that turned out wider, they stand where they belong at once.
  const did = useRef({ open, period, at: -Infinity });
  useLayoutEffect(() => {
    if (did.current.open !== open || did.current.period !== period) did.current = { open, period, at: performance.now() };
  }, [open, period]);
  const laid = useRef({ wordWidth, width });
  useLayoutEffect(() => {
    const same = laid.current.wordWidth === wordWidth && laid.current.width === width;
    laid.current = { wordWidth, width };
    const el = ground.current;
    if (!el || (same && performance.now() - did.current.at < GLIDE)) return;
    el.dataset.still = "";
    let frame = requestAnimationFrame(() => (frame = requestAnimationFrame(() => delete el.dataset.still)));
    return () => {
      cancelAnimationFrame(frame);
      delete el.dataset.still;
    };
  }, [wordWidth, width, height]);
  return (
    <div ref={ground} className={names("relative min-w-0", colorsOf(worse), !narrow && "min-h-400", className)} role="group" aria-label={ariaLabel}>
      {/* A narrow board is as tall as its tiles need, and the page scrolls it; any other fills the room it is given. A tile that
          stands aside may have its place of a larger board, which must not make the page scroll. */}
      <div
        ref={measure}
        className={names("overflow-clip", narrow ? "relative" : "absolute inset-0")}
        style={narrow && board ? { height: board.height } : undefined}
      >
        {board &&
          tiles
            .filter((x) => x.value > 0)
            .map((x) => (
              <Tile
                key={x.id}
                tile={x}
                at={placed.get(x.id)}
                state={!placed.has(x.id) ? "away" : one ? "open" : "among"}
                format={formatValue}
                step={at}
                running={running}
                onOpen={onOpen && !x.still ? () => onOpen(x.id) : undefined}
                onOpenField={onOpenField && ((field) => onOpenField(x.id, field))}
              />
            ))}
        {folded.length > 0 && <Rest tiles={folded} width={width} format={formatValue} onOpen={onRest} />}
      </div>
    </div>
  );
}
