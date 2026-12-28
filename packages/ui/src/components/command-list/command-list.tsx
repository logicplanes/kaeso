import {
  createContext,
  forwardRef,
  useCallback,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
} from "react";
import { defaultRangeExtractor, observeElementRect, useVirtualizer, type Range, type Virtualizer } from "@tanstack/react-virtual";
import { cn } from "../../utils/cn.js";
import { useInDialog } from "../../utils/inset.js";
import { figures } from "../../utils/figures.js";
import { FADE, markEdges } from "../../hooks/scroll-edges.js";
import { useCoarsePointer } from "../../hooks/use-coarse-pointer.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "../icon/icon.js";
import { Highlight } from "../combobox/combobox.js";
import { MENU_HINT, MENU_ITEM, MENU_LABEL } from "../menu/styles.js";
import { OptionCheckbox } from "../select/option-checkbox.js";
import { useUiText } from "../../i18n/context.js";
import { itemMatch } from "./match.js";

export const KAESO_COMMAND_LIST_VARIANTS = {
  height: {
    popover: { classes: "picker-limits flex-auto", description: "At most 480px or 70% of the window, shrinking to its rows: a popover (default)" },
    inline: {
      classes: "max-h-360 rounded-group bg-raised shadow-xs",
      description: "Its rows' height up to 360px, kept while searching: on a dialog's own plate from edge to edge, elsewhere in a raised frame",
    },
    fill: { classes: "min-h-0 flex-1", description: "Fills its parent: a phone sheet or a command palette" },
  },
  size: {
    md: { classes: "", description: "A 44px search over 32px rows (default)" },
    lg: {
      classes: "",
      description: "A 52px search over 32px rows (48px for a finger), its icon on the rows' icon line and its text on their labels' line: the command palette",
    },
  },
} as const;

const SIZES = {
  md: { search: "h-44 gap-10 px-16", input: "text-body", row: 32, finger: 44, row2: 52, item: "", render: "gap-8", caption: "px-16", phone: "foot:mx-10" },
  lg: {
    search: "h-52 gap-10 px-18",
    input: "text-body-lg font-regular",
    row: 32,
    finger: 48,
    row2: 52,
    item: "h-full gap-10 px-12",
    render: "gap-10",
    caption: "px-18",
    phone: "foot:mx-8",
  },
} as const;

export type CommandListHeight = keyof typeof KAESO_COMMAND_LIST_VARIANTS.height;

export interface CommandListRowState {
  query: string;
  active: boolean;
  selected: boolean;
}

export interface CommandListItem {
  value: string;
  label: string;
  keywords?: readonly string[] | undefined;
  leading?: ReactNode | undefined;
  meta?: ReactNode | undefined;
  render?: ((state: CommandListRowState) => ReactNode) | undefined;
  disabled?: boolean | undefined;
  /** Others come in its place once it is chosen, such as the rest of its group; the highlight goes to the first of them. */
  yields?: boolean | undefined;
  lines?: 1 | 2 | undefined;
}

export interface CommandListGroup {
  id: string;
  label?: string | undefined;
  leading?: ReactNode | undefined;
  count?: ReactNode | undefined;
  /** How many a search found, where not all of them are shown. */
  found?: number | undefined;
  loading?: boolean | undefined;
  items: CommandListItem[];
}

export interface CommandListProps {
  groups: CommandListGroup[];
  "aria-label": string;
  value?: string | readonly string[] | null | undefined;
  multiple?: boolean | undefined;
  onSelect?: ((value: string) => void) | undefined;
  query?: string | undefined;
  defaultQuery?: string | undefined;
  onQueryChange?: ((query: string) => void) | undefined;
  placeholder?: string | undefined;
  emptyText?: ReactNode | undefined;
  toolbar?: ReactNode | undefined;
  /** What stands under the rows; a function hears which one is chosen. */
  footer?: ReactNode | ((active: CommandListItem | undefined) => ReactNode) | undefined;
  /** In the place of the search's icon. */
  searchLead?: ReactNode | undefined;
  searchPrefix?: ReactNode | undefined;
  /** At the end of the search's line, such as what it searches in. */
  searchEnd?: ReactNode | undefined;
  loading?: boolean | undefined;
  onInputKeyDown?: ((event: KeyboardEvent<HTMLInputElement>) => void) | undefined;
  size?: keyof typeof KAESO_COMMAND_LIST_VARIANTS.size | undefined;
  height?: CommandListHeight | undefined;
  autoFocus?: boolean | undefined;
  /** Which page the rows are of; another one begins at its first row. */
  page?: string | undefined;
  /** The row chosen first, if it is there. */
  startAt?: string | undefined;
  onEscape?: (() => void) | undefined;
  escapeClears?: boolean | undefined;
  match?: ((item: CommandListItem, query: string) => number) | undefined;
  counts?: boolean | undefined;
  /** How many of the rows are results, where some only lead on from them. */
  found?: number | undefined;
  inputProps?: { [attribute: `data-${string}`]: string } | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const HEADER = 28;
const GROUP_GAP = 8;
const EDGE = 6;
const ANNOUNCE_AFTER = 500;
const SEARCH = { md: 44, lg: 52 } as const;
const EMPTY = 80;
const FALLBACK_VIEWPORT = 480;
// A popover shows about 14 rows and the virtualizer draws 4 more on each side; past that, drawing every row
// costs more than virtualizing, and a model row with its logo, highlights and capability marks is costly.
const VIRTUALIZE_ABOVE = 40;

export const CommandListHeightContext = createContext<CommandListHeight | null>(null);

type Row =
  | { kind: "header"; group: CommandListGroup; gi: number }
  | { kind: "loading"; gi: number }
  | { kind: "item"; item: CommandListItem; gi: number; option: number; score: number; key: string };

function rowKeys(items: CommandListItem[]) {
  const seen = new Map<string, number>();
  const keys = new Map<CommandListItem, string>();
  for (const item of items) {
    const n = seen.get(item.value) ?? 0;
    seen.set(item.value, n + 1);
    keys.set(item, n ? `${item.value}\u0000${n}` : item.value);
  }
  return keys;
}

function buildRows(shown: { group: CommandListGroup; items: { item: CommandListItem; score: number }[] }[]) {
  const rows: Row[] = [];
  const options: { row: number; item: CommandListItem; gi: number }[] = [];
  const spans: { first: number; last: number }[] = [];
  shown.forEach(({ group, items }, gi) => {
    const first = rows.length;
    if (group.label) rows.push({ kind: "header", group, gi });
    if (group.loading && items.length === 0) rows.push({ kind: "loading", gi });
    const keys = rowKeys(group.items);
    for (const { item, score } of items) {
      options.push({ row: rows.length, item, gi });
      rows.push({ kind: "item", item, gi, option: options.length - 1, score, key: keys.get(item) ?? item.value });
    }
    spans.push({ first, last: rows.length - 1 });
  });
  return { rows, options, spans };
}

interface Heights {
  one: number;
  two: number;
}
const sizeOf = (row: Row | undefined, h: Heights) => (row?.kind === "header" ? HEADER : row?.kind === "item" && row.item.lines === 2 ? h.two : h.one);
const gapAfter = (rows: Row[], i: number) => {
  const next = rows[i + 1];
  return next && next.gi !== rows[i]?.gi ? GROUP_GAP : 0;
};

function rowOffsets(rows: Row[], h: Heights) {
  const out = [EDGE];
  rows.forEach((row, i) => out.push((out[i] ?? EDGE) + sizeOf(row, h) + gapAfter(rows, i)));
  return out;
}

function visibleGroups(groups: CommandListGroup[], query: string, match: (item: CommandListItem, query: string) => number) {
  const q = query.trim();
  const kept = (g: { group: CommandListGroup; items: unknown[] }) => g.items.length > 0 || !!g.group.loading;
  if (!q) return groups.map((g) => ({ group: g, items: g.items.map((item) => ({ item, score: 1 })) })).filter(kept);
  return groups
    .map((g, order) => {
      const items = g.items
        .map((item) => ({ item, score: match(item, q) }))
        .filter((m) => m.score > 0)
        .sort((a, b) => b.score - a.score);
      return { group: g, items, order, best: items[0]?.score ?? 0 };
    })
    .filter(kept)
    .sort((a, b) => b.best - a.best || a.order - b.order);
}

function observeWithFallback(instance: Virtualizer<HTMLDivElement, Element>, cb: (rect: { width: number; height: number }) => void) {
  return observeElementRect(instance, (rect) => cb(rect.height > 0 ? rect : { width: rect.width, height: FALLBACK_VIEWPORT }));
}

export const CommandList = forwardRef<HTMLInputElement, CommandListProps>(function CommandList(
  {
    groups,
    "aria-label": ariaLabel,
    value,
    multiple,
    onSelect,
    query: controlledQuery,
    defaultQuery = "",
    onQueryChange,
    placeholder,
    emptyText,
    toolbar,
    footer,
    searchLead,
    searchPrefix,
    searchEnd,
    loading,
    onInputKeyDown,
    size = "md",
    height: heightProp,
    autoFocus,
    page,
    startAt,
    onEscape,
    escapeClears = true,
    match = itemMatch,
    counts = true,
    found,
    inputProps,
    className,
    "data-force": force,
  },
  ref,
) {
  const t = useUiText();
  const fromFrame = useContext(CommandListHeightContext);
  const height = heightProp ?? fromFrame ?? "popover";
  const uid = useId();
  const listId = `${uid}-list`;
  const [ownQuery, setOwnQuery] = useState(defaultQuery);
  const query = controlledQuery ?? ownQuery;
  const coarse = useCoarsePointer();
  const look = SIZES[size];
  const rowHeight = coarse ? look.finger : look.row;
  const heights = useMemo(() => ({ one: rowHeight, two: look.row2 }), [rowHeight, look.row2]);
  const commands = value === undefined && !multiple;
  const checks = !multiple && !commands;
  const selected = useMemo(() => new Set(value == null ? [] : typeof value === "string" ? [value] : value), [value]);
  // In a dialog it stands on the dialog's own plate: a frame there would be a box in a box.
  const flush = useInDialog() && height === "inline";
  // Every line starts where a dialog's does, there and on a phone's sheet; only a frame keeps its own edge.
  const edge = flush ? "px-20" : height !== "inline" && "foot:px-20";
  // The column of the check only where there is one: without it the numbers would end before the edge for no reason.
  const checkColumn = checks && selected.size > 0;

  const shown = useMemo(() => visibleGroups(groups, query, match), [groups, query, match]);
  const { rows, options, spans } = useMemo(() => buildRows(shown), [shown]);
  const labelled = shown.some((g) => g.group.label);
  const fits = height === "inline" && !toolbar && !footer;
  const unfiltered = useMemo(() => {
    if (!fits) return 0;
    const all = buildRows(visibleGroups(groups, "", match)).rows;
    return (rowOffsets(all, heights)[all.length] ?? EDGE) - EDGE;
  }, [fits, groups, match, heights]);
  const fitted = fits ? { height: SEARCH[size] + 2 * EDGE + Math.max(unfiltered, EMPTY) } : undefined;
  const offsets = useMemo(() => rowOffsets(rows, heights), [rows, heights]);

  const firstEnabled = useCallback(
    (from: number, step: 1 | -1) => {
      for (let i = from; i >= 0 && i < options.length; i += step) if (!options[i]?.item.disabled) return i;
      return -1;
    },
    [options],
  );
  const initialActive = () => {
    const chosen = options.findIndex((o) => selected.has(o.item.value) && !o.item.disabled);
    return chosen >= 0 ? chosen : firstEnabled(0, 1);
  };
  const [active, setActive] = useState(initialActive);
  const signature = useMemo(() => `${page ?? ""}\u0000${query.trim()}\u0000${options.map((o) => o.item.value).join("\u0000")}`, [options, query, page]);
  const [shownFor, setShownFor] = useState({ signature, query, page, options, list: 0 });
  if (shownFor.signature !== signature) {
    const sameList = shownFor.query.trim() === query.trim() && shownFor.page === page;
    setShownFor({ signature, query, page, options, list: sameList ? shownFor.list : shownFor.list + 1 });
    // Results that arrive for the same search leave the highlight on the option someone moved it to.
    const moved = sameList && active > 0 ? shownFor.options[active]?.item.value : undefined;
    const same = (all: typeof options) => all.flatMap((o, i) => (o.item.value === moved && !o.item.disabled ? [i] : []));
    const still = moved === undefined ? -1 : (same(options)[same(shownFor.options).indexOf(active)] ?? -1);
    const instead = moved !== undefined && shownFor.options[active]?.item.yields ? firstEnabled(Math.min(active, options.length - 1), 1) : -1;
    const back = sameList || startAt === undefined ? -1 : options.findIndex((o) => o.item.value === startAt);
    setActive([still, instead, back].find((i) => i >= 0) ?? (query.trim() ? firstEnabled(0, 1) : initialActive()));
  }
  const activeRef = useRef(active);
  activeRef.current = active;

  const scroller = useRef<HTMLDivElement | null>(null);
  const virtual = rows.length > VIRTUALIZE_ABOVE;
  const virtualizer = useVirtualizer<HTMLDivElement, Element>({
    enabled: virtual,
    count: rows.length,
    getScrollElement: () => scroller.current,
    initialOffset: () => scroller.current?.scrollTop ?? 0,
    estimateSize: (i) => sizeOf(rows[i], heights) + gapAfter(rows, i),
    overscan: 4,
    useFlushSync: false,
    paddingStart: EDGE,
    paddingEnd: EDGE,
    scrollPaddingStart: (labelled ? HEADER : 0) + FADE,
    scrollPaddingEnd: FADE,
    observeElementRect: observeWithFallback,
    initialRect: { width: 0, height: FALLBACK_VIEWPORT },
    rangeExtractor: (range: Range) => {
      const activeRow = options[activeRef.current]?.row;
      const keep = defaultRangeExtractor(range);
      return activeRow === undefined || keep.includes(activeRow) ? keep : [...keep, activeRow].sort((a, b) => a - b);
    },
  });
  const keyboardMove = useRef(false);
  const byKeyboard = useRef(false);
  const pointer = useRef<{ x: number; y: number } | null>(null);
  // A browser also says the mouse moved when the rows moved under it. Only a hand chooses.
  const moves = (e: MouseEvent) => {
    const { screenX: x, screenY: y } = e;
    const was = pointer.current;
    pointer.current = { x, y };
    return was ? was.x !== x || was.y !== y : e.movementX !== 0 || e.movementY !== 0;
  };
  useLayoutEffect(() => {
    if (virtual) virtualizer.measure();
  }, [rowHeight, virtualizer, virtual]);
  const reveal = (row: number, align: "auto" | "center") => {
    if (virtual) return virtualizer.scrollToIndex(row, { align });
    const el = scroller.current;
    if (align === "center") {
      // Nobody asked for the row: the list goes to it, never the page the list stands in.
      if (el) el.scrollTop = (offsets[row] ?? 0) - (el.clientHeight - sizeOf(rows[row], heights)) / 2;
      return;
    }
    const option = options.find((o) => o.row === row);
    if (option) document.getElementById(optionId(options.indexOf(option)))?.scrollIntoView?.({ block: "nearest" });
  };
  useEffect(() => {
    const row = options[active]?.row;
    if (row === undefined) return;
    if (keyboardMove.current) {
      keyboardMove.current = false;
      reveal(row, "auto");
    }
  });
  const activeRow = active > 0 ? options[active]?.row : undefined;
  const lastSignature = useRef(signature);
  useEffect(() => {
    if (lastSignature.current === signature) return;
    lastSignature.current = signature;
    // More results can push the highlighted row out of sight, where Enter would open something nobody sees.
    if (byKeyboard.current && activeRow !== undefined) reveal(activeRow, "auto");
  });
  const opened = useRef(false);
  useLayoutEffect(() => {
    if (opened.current) return;
    opened.current = true;
    // The first one is in sight as it is, and asking for it would scroll a page the list stands in.
    if (activeRow !== undefined) reveal(activeRow, "center");
  });
  const listShown = useRef(shownFor.list);
  useLayoutEffect(() => {
    if (listShown.current === shownFor.list) return;
    listShown.current = shownFor.list;
    // Another search or page begins at its first row, however far down the one before it was scrolled.
    if (scroller.current) scroller.current.scrollTop = 0;
    if (activeRow !== undefined) reveal(activeRow, "center");
  });

  const setQuery = (next: string) => {
    if (controlledQuery === undefined) setOwnQuery(next);
    onQueryChange?.(next);
  };
  const move = (to: number) => {
    if (to < 0) return;
    keyboardMove.current = true;
    byKeyboard.current = true;
    setActive(to);
  };
  const pageRows = () => Math.max(1, Math.floor((scroller.current?.clientHeight || FALLBACK_VIEWPORT) / rowHeight) - 1);
  const choose = (i: number) => {
    const o = options[i];
    if (!o || o.item.disabled) return;
    setActive(i);
    onSelect?.(o.item.value);
  };
  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    // Enter and the arrows belong to what an input method offers until a word is put together.
    if (e.nativeEvent.isComposing) return;
    onInputKeyDown?.(e);
    if (e.defaultPrevented || e.altKey || e.metaKey || e.ctrlKey) return;
    const last = options.length - 1;
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        move(active < 0 ? firstEnabled(0, 1) : firstEnabled(active + 1, 1) >= 0 ? firstEnabled(active + 1, 1) : firstEnabled(0, 1));
        break;
      case "ArrowUp":
        e.preventDefault();
        move(active < 0 ? firstEnabled(last, -1) : firstEnabled(active - 1, -1) >= 0 ? firstEnabled(active - 1, -1) : firstEnabled(last, -1));
        break;
      case "Home":
        if (e.shiftKey) return;
        e.preventDefault();
        move(firstEnabled(0, 1));
        break;
      case "End":
        if (e.shiftKey) return;
        e.preventDefault();
        move(firstEnabled(last, -1));
        break;
      case "PageDown":
        e.preventDefault();
        move(firstEnabled(Math.min(last, Math.max(active, 0) + pageRows()), -1));
        break;
      case "PageUp":
        e.preventDefault();
        move(firstEnabled(Math.max(0, active - pageRows()), 1));
        break;
      case "Enter":
        if (active < 0) return;
        e.preventDefault();
        e.stopPropagation();
        choose(active);
        break;
      case "Escape":
        if (query && escapeClears) {
          e.preventDefault();
          e.stopPropagation();
          setQuery("");
        } else if (onEscape) {
          e.preventDefault();
          e.stopPropagation();
          onEscape();
        }
        break;
    }
  };

  const optionId = (i: number) => `${uid}-${i}-${(options[i]?.item.value ?? "").replace(/\s/g, "_")}`;
  const groupLabelId = (gi: number) => `${uid}-g-${gi}`;
  const header = (group: CommandListGroup, gi: number) => {
    const count = !counts || group.loading ? undefined : query.trim() ? (group.found ?? shown[gi]?.items.length ?? 0) : group.count;
    return (
      <div aria-hidden className={cn(MENU_LABEL, "sticky top-0 z-10 gap-10 bg-raised forced-colors:mx-1", look.caption, edge)}>
        {group.leading}
        <span id={groupLabelId(gi)} className="min-w-0 truncate">
          {group.label}
        </span>
        {count !== undefined && <span className="ml-auto shrink-0 font-regular text-fg-tertiary tabular">{count}</span>}
        {count !== undefined && checkColumn && <span className="size-16 shrink-0" />}
      </div>
    );
  };
  const option = (row: Extract<Row, { kind: "item" }>) => {
    const { item, option: i } = row;
    const isActive = i === active;
    const isSelected = commands ? isActive : selected.has(item.value);
    const state = { query, active: isActive, selected: isSelected };
    return (
      <div
        id={optionId(i)}
        role="option"
        aria-selected={isSelected}
        aria-setsize={options.length}
        aria-posinset={i + 1}
        {...(item.disabled ? { "aria-disabled": true, "data-disabled": "" } : {})}
        {...(isActive ? { "data-highlighted": "" } : {})}
        {...(isSelected ? { "data-selected": "" } : {})}
        onMouseMove={(e) => {
          if (!moves(e)) return;
          byKeyboard.current = false;
          if (!isActive && !item.disabled) setActive(i);
        }}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => choose(i)}
        className={cn(MENU_ITEM, "group/opt mx-6 w-auto", look.item, flush ? "mx-10" : edge && look.phone, item.lines === 2 && "py-8")}
      >
        {multiple && <OptionCheckbox />}
        {item.leading}
        {item.render ? (
          <span className={cn("flex min-w-0 flex-1 items-center", look.render)}>{item.render(state)}</span>
        ) : (
          <span className="min-w-0 flex-1 truncate">
            <Highlight text={item.label} query={query} />
          </span>
        )}
        {item.meta !== undefined && <span className={cn(MENU_HINT, "pl-8 font-regular", figures(item.meta))}>{item.meta}</span>}
        {checkColumn && (
          <span aria-hidden className="flex size-16 shrink-0 items-center justify-center text-fg">
            {isSelected && <Icon icon={icons.check} size="sm" />}
          </span>
        )}
      </div>
    );
  };

  const indexes = virtual ? virtualizer.getVirtualItems().map((v) => v.index) : rows.map((_, i) => i);
  const rendered = new Map<number, number[]>();
  for (const index of indexes) {
    const row = rows[index];
    if (!row) continue;
    const list = rendered.get(row.gi) ?? [];
    if (row.kind !== "header") list.push(index);
    rendered.set(row.gi, list);
  }
  const empty = rows.length === 0;
  const trimmed = query.trim();
  const emptyMessage = loading
    ? t("commandList.loading", "Loading…")
    : (emptyText ?? (trimmed ? t("commandList.noResultsFor", "No results for “{query}”", { query: trimmed }) : t("commandList.noResults", "No results")));
  const [heard, setHeard] = useState<{ query: string; count: number; empty: boolean } | null>(null);
  const typedFrom = useRef(query);
  const count = found ?? options.length;
  const nothing = found === undefined ? empty : found === 0;
  useEffect(() => {
    if (query === typedFrom.current) return;
    const timer = setTimeout(() => setHeard({ query: trimmed, count, empty: nothing }), ANNOUNCE_AFTER);
    return () => clearTimeout(timer);
  }, [query, trimmed, count, nothing]);
  useLayoutEffect(() => {
    if (scroller.current) markEdges(scroller.current);
  });
  return (
    <div
      {...(force ? { "data-force": force } : {})}
      className={cn(
        "relative flex min-w-0 flex-col overflow-hidden",
        flush ? "max-h-360 list-flush" : KAESO_COMMAND_LIST_VARIANTS.height[height].classes,
        className,
      )}
      {...(fitted ? { style: fitted } : {})}
    >
      {loading && (
        <span aria-hidden className="absolute inset-x-0 top-0 h-2 overflow-hidden">
          <span className="block h-full w-1/3 animate-indeterminate bg-fg-tertiary" />
        </span>
      )}
      <div
        onMouseDown={(e) => {
          if (e.target !== e.currentTarget) return;
          e.preventDefault();
          e.currentTarget.querySelector("input")?.focus();
        }}
        className={cn("flex shrink-0 cursor-text items-center hairline-b-strong", look.search, edge)}
      >
        {searchLead ?? <Icon icon={icons.search} size="sm" className="text-fg-tertiary" />}
        {searchPrefix}
        <input
          ref={ref}
          {...inputProps}
          role="combobox"
          aria-expanded="true"
          aria-controls={listId}
          aria-autocomplete="list"
          aria-label={placeholder ?? t("commandList.search", "Search")}
          {...(active >= 0 && options.length > 0 ? { "aria-activedescendant": optionId(active) } : {})}
          // In a picker on a touch screen its list comes first: a keyboard nobody asked for yet would lie over it.
          {...(autoFocus && !(coarse && fromFrame) ? { autoFocus: true, "data-autofocus": "" } : {})}
          type="text"
          autoComplete="off"
          spellCheck={false}
          placeholder={placeholder ?? t("commandList.search", "Search")}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={onKeyDown}
          className={cn("min-w-0 flex-1 bg-transparent text-ellipsis text-fg outline-none placeholder:text-fg-tertiary", look.input)}
        />
        {searchEnd}
      </div>
      {toolbar && <div className="flex shrink-0 flex-wrap items-center gap-8 px-4 py-6 hairline-b-strong foot:px-8">{toolbar}</div>}
      <div
        ref={scroller}
        id={listId}
        role="listbox"
        aria-label={ariaLabel}
        {...(multiple ? { "aria-multiselectable": true } : {})}
        {...(loading ? { "aria-busy": true } : {})}
        data-dialog-body=""
        onScroll={(e) => markEdges(e.currentTarget)}
        // Its fade begins under the group's name, which stays in sight.
        style={{ ["--k-more-top" as string]: labelled ? `${HEADER}px` : "0px", ["--k-more-start" as string]: labelled ? `${HEADER}px` : "0px" }}
        className={cn("@container min-h-0 overflow-y-auto overscroll-contain scroll-more scrollbar-quiet", height === "popover" ? "flex-auto" : "flex-1")}
      >
        {empty ? (
          <div
            aria-hidden
            className="flex h-full min-h-80 items-center justify-center px-16 text-center text-body text-fg-secondary text-balance wrap-anywhere"
          >
            {emptyMessage}
          </div>
        ) : (
          <div role="presentation" className="relative w-full" style={{ height: (offsets[rows.length] ?? 0) + EDGE }}>
            {[...rendered].map(([gi, indexes]) => {
              const span = spans[gi];
              const group = shown[gi]?.group;
              if (!span || !group) return null;
              const top = offsets[span.first] ?? 0;
              const bottom = (offsets[span.last] ?? top) + sizeOf(rows[span.last], heights);
              return (
                <div
                  key={group.id}
                  {...(group.label ? { role: "group", "aria-labelledby": groupLabelId(gi) } : { role: "presentation" })}
                  className="absolute left-0 w-full"
                  style={{ top, height: bottom - top }}
                >
                  {group.label && header(group, gi)}
                  {indexes.map((index) => {
                    const row = rows[index];
                    if (row?.kind !== "item" && row?.kind !== "loading") return null;
                    // Keyed by option, not position: when results arrive above a row, its element must keep choosing the same option.
                    return (
                      <div
                        key={row.kind === "item" ? row.key : "loading"}
                        role="presentation"
                        className="absolute left-0 w-full"
                        style={{ top: (offsets[index] ?? 0) - top, height: sizeOf(row, heights) }}
                      >
                        {row.kind === "item" ? (
                          option(row)
                        ) : (
                          <div aria-hidden className={cn("flex h-full items-center text-body text-fg-tertiary", look.caption, edge)}>
                            {t("commandList.loading", "Loading…")}
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              );
            })}
          </div>
        )}
      </div>
      <span role="status" className="sr-only">
        {heard && (heard.empty ? emptyMessage : t("commandList.results", "{count, plural, one {# result} other {# results}}", { count: heard.count }))}
      </span>
      {typeof footer === "function" ? footer(options[active]?.item) : footer}
    </div>
  );
});
CommandList.displayName = "CommandList";
