import type * as React from "react";
import { forwardRef, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type KeyboardEvent, type ReactNode } from "react";
import {
  flexRender,
  getCoreRowModel,
  getSortedRowModel,
  useReactTable,
  type ColumnDef,
  type Row,
  type RowSelectionState,
  type SortingState,
} from "@tanstack/react-table";
import { useVirtualizer } from "@tanstack/react-virtual";
import { cn } from "../../utils/cn.js";
import { observeResize } from "../../utils/observe-resize.js";
import { GutterContent, useGutterPadded, useInset, useRaised } from "../../utils/inset.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "../icon/icon.js";
import { CheckboxBox } from "../checkbox/checkbox.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { Empty } from "../empty/empty.js";
import { ghostAround, ghostOpacity } from "../empty/ghost.js";
import { Button } from "../button/button.js";
import { Pagination } from "../pagination/pagination.js";
import { ContextMenu } from "../menu/menu.js";
import { Text } from "../text/text.js";
import { TruncatedText } from "../text/truncated.js";
import { STATUS_TONE_TEXT, type StatusTone } from "../../utils/tone.js";
import { scrollParent } from "../../hooks/scroll-parent.js";
import { useScrollMargin } from "../../hooks/use-scroll-margin.js";
import { useStickyTop } from "../../hooks/use-sticky-top.js";
import { useUiText } from "../../i18n/context.js";
import { useFormatters } from "../../i18n/formatters.js";
import type { Formatters } from "../../format/index.js";
import { useScrollFadeX } from "../../hooks/use-scroll-fade.js";
import { useCoarsePointer } from "../../hooks/use-coarse-pointer.js";
import { selectsText } from "../../utils/selects-text.js";
import { TIME_COLUMNS } from "./time-columns.js";

export const KAESO_DATA_TABLE_VARIANTS = {
  density: {
    compact: { classes: "h-36 coarse:h-44", description: "36px rows; 44px with a coarse pointer" },
    default: { classes: "h-40 coarse:h-44", description: "40px rows (default); 44px with a coarse pointer" },
    comfortable: { classes: "h-48", description: "48px rows" },
  },
} as const;
export const KAESO_DATA_TABLE_DEFAULT_VARIANTS = { density: "default" } as const;

declare module "@tanstack/react-table" {
  interface ColumnMeta<TData, TValue> {
    align?: "start" | "end" | undefined;
    priority?: number | undefined;
    grow?: boolean | undefined;
    minWidth?: number | undefined;
    mono?: boolean | undefined;
    text?: ((row: TData, format: Formatters) => string) | undefined;
    tone?: ((row: TData) => StatusTone | undefined) | undefined;
  }
}

export interface DataTableProps<T> {
  data: T[];
  columns: ColumnDef<T, any>[];
  getRowId?: ((row: T) => string) | undefined;
  density?: keyof typeof KAESO_DATA_TABLE_VARIANTS.density | undefined;
  onRowClick?: ((row: T) => void) | undefined;
  rowMenu?: ((row: T) => ReactNode) | undefined;
  selectable?: boolean | undefined;
  canSelectRow?: ((row: T) => boolean) | undefined;
  selection?: RowSelectionState | undefined;
  onSelectionChange?: ((selection: RowSelectionState) => void) | undefined;
  sorting?: SortingState | undefined;
  onSortingChange?: ((sorting: SortingState) => void) | undefined;
  manualSorting?: boolean | undefined;
  loading?: boolean | undefined;
  error?: ReactNode | undefined;
  onRetry?: (() => void) | undefined;
  empty?: ReactNode | undefined;
  hasMore?: boolean | undefined;
  loadingMore?: boolean | undefined;
  onLoadMore?: (() => void) | undefined;
  stickyFirstColumn?: boolean | undefined;
  listOnPhone?: boolean | undefined;
  virtualizeAbove?: number | undefined;
  "aria-label": string;
  className?: string | undefined;
  activeRowId?: string | undefined;
  freshRowIds?: ReadonlySet<string> | undefined;
  onHiddenColumnsChange?: ((ids: string[]) => void) | undefined;
  "data-force-row"?: string | undefined;
}

const ROW_H = { compact: 36, default: 40, comfortable: 48 } as const;

export const DATA_TABLE_GROW_MIN = 136;

type FitColumn = { id: string; size: number; priority: number; grow: boolean; minWidth: number | undefined; fixed?: boolean | undefined };

export function fitColumns(columns: FitColumn[], width: number, reserve = 48): { hidden: string[]; tight: boolean; overflow: boolean } {
  if (!width) return { hidden: [], tight: false, overflow: false };
  const byPriority = [...columns].sort((a, b) => a.priority - b.priority);
  let used = reserve;
  const keep = new Set<string>();
  for (const c of byPriority) {
    used += c.size;
    if (used <= width || c.priority <= 1 || c.fixed) keep.add(c.id);
  }
  const kept = columns.filter((c) => keep.has(c.id));
  const full = kept.reduce((a, c) => a + c.size, reserve);
  let least = kept.reduce((a, c) => a + (c.grow ? growMin(c) : c.size), 0);
  if (least > width && kept.some((c) => c.grow)) {
    const last = kept[kept.length - 1];
    for (const c of [...kept].reverse()) {
      if (least <= width) break;
      if (c.grow || c.fixed || c === last) continue;
      keep.delete(c.id);
      least -= c.size;
    }
  }
  return { hidden: columns.filter((c) => !keep.has(c.id)).map((c) => c.id), tight: full > width, overflow: least > width };
}

function contentWidth(el: HTMLElement): number {
  const style = getComputedStyle(el);
  return el.getBoundingClientRect().width - (parseFloat(style.paddingLeft) || 0) - (parseFloat(style.paddingRight) || 0);
}

function nameColumn<T>(columns: ColumnDef<T, any>[]): ColumnDef<T, any> | undefined {
  const labelled = columns.filter((c) => c.id && c.meta?.text && c.meta.align !== "end");
  return labelled.find((c) => !TIME_COLUMNS.has(c)) ?? labelled[0] ?? columns[0];
}

function rowName<T>(column: ColumnDef<T, any> | undefined, row: Row<T>, format: Formatters): string | undefined {
  if (!column?.id) return undefined;
  const text = column.meta?.text?.(row.original, format);
  if (text) return text;
  const raw = row.getValue(column.id);
  return typeof raw === "string" && raw ? raw : undefined;
}

const FOCUSABLE = "a[href], button, input, select, textarea, [tabindex], [contenteditable=true]";
const TEXT_ENTRY = "input:not([type=checkbox]):not([type=radio]), textarea, select, [contenteditable=true]";

function cellWidgets(row: HTMLElement): HTMLElement[] {
  return [...row.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
    (w) => !w.closest("[role=checkbox], [aria-hidden=true], [hidden]") && !w.matches(":disabled, input[type=checkbox]"),
  );
}

function headTargets(head: HTMLElement | null): HTMLElement[] {
  if (!head) return [];
  return [...head.querySelectorAll<HTMLElement>("[role=columnheader]")].flatMap((th) => {
    const target = th.querySelector<HTMLElement>("[role=checkbox], button") ?? th.querySelector<HTMLElement>("[role=separator]");
    return target ? [target] : [];
  });
}

function rowTone(raised: boolean, on: boolean) {
  if (on)
    return cn(
      "controls-on-fill",
      raised ? "bg-raised-pressed hover:raised-selected-hover active:raised-selected-hover" : "bg-fill-2 hover:bg-fill-3 active:bg-fill-3",
    );
  return raised ? "hover:bg-raised-hover active:bg-raised-pressed hover:controls-on-fill" : "hover:bg-fill-1 active:bg-fill-2 hover:controls-on-fill";
}

const GHOST_ROWS = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9];

const growMin = (c: { size: number; minWidth: number | undefined }) => Math.min(c.size, c.minWidth ?? DATA_TABLE_GROW_MIN);

function DataTableInner<T>(
  {
    data,
    columns: userColumns,
    getRowId,
    density = "default",
    onRowClick,
    rowMenu,
    selectable,
    canSelectRow,
    selection,
    onSelectionChange,
    sorting: sortingProp,
    onSortingChange,
    manualSorting,
    loading,
    error,
    onRetry,
    empty,
    hasMore,
    loadingMore,
    onLoadMore,
    stickyFirstColumn,
    listOnPhone,
    // Below a page of 100 rows, so a full page is drawn by visible rows from the start and the next page loads into the
    // same rows instead of redrawing every row of the table.
    virtualizeAbove = 50,
    className,
    activeRowId,
    freshRowIds,
    onHiddenColumnsChange,
    "aria-label": ariaLabel,
    "data-force-row": forceRow,
  }: DataTableProps<T>,
  ref: React.Ref<HTMLDivElement>,
) {
  const inset = useInset();
  const raised = useRaised();
  const padded = useGutterPadded();
  const t = useUiText();
  const format = useFormatters();
  const [sortingInner, setSortingInner] = useState<SortingState>([]);
  const [selectionInner, setSelectionInner] = useState<RowSelectionState>({});
  const [focusRow, setFocusRow] = useState(0);
  const [zone, setZone] = useState<"head" | "body">("body");
  const [headStop, setHeadStop] = useState(0);
  const anchor = useRef<{ id: string; base: RowSelectionState } | null>(null);
  const sorting = sortingProp ?? sortingInner;
  const rowSelection = selection ?? selectionInner;
  const columns = useMemo<ColumnDef<T, any>[]>(() => {
    if (!selectable) return userColumns;
    return [
      {
        id: "__select",
        size: 44,
        enableSorting: false,
        enableResizing: false,
        meta: { priority: 1 },
        header: ({ table }) => (
          <CheckboxBox
            aria-label={t("dataTable.selectAllRows", "Select all rows")}
            checked={table.getIsAllRowsSelected()}
            indeterminate={table.getIsSomeRowsSelected() && !table.getIsAllRowsSelected()}
            onCheckedChange={(c) => table.toggleAllRowsSelected(c)}
          />
        ),
        cell: ({ row }) => {
          const name = rowName(nameColumn(userColumns), row, format);
          return (
            <CheckboxBox
              aria-label={name ? t("dataTable.selectNamed", "Select {name}", { name }) : t("dataTable.selectRow", "Select row")}
              checked={row.getIsSelected()}
              disabled={!row.getCanSelect()}
              onCheckedChange={(c) => row.toggleSelected(c)}
            />
          );
        },
      },
      ...userColumns,
    ];
  }, [userColumns, selectable, t, format]);

  // A row keeps the values it once read from its columns until the data is new. Columns can change alone, for example
  // when the names behind the ids they show arrive, so new columns count as new data.
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const current = useMemo(() => [...data], [data, userColumns]);
  const table = useReactTable({
    data: current,
    columns,
    state: { sorting, rowSelection },
    onSortingChange: (u) => {
      const next = typeof u === "function" ? u(sorting) : u;
      anchor.current = null;
      if (!sortingProp) setSortingInner(next);
      onSortingChange?.(next);
    },
    onRowSelectionChange: (u) => {
      const next = typeof u === "function" ? u(rowSelection) : u;
      if (!selection) setSelectionInner(next);
      onSelectionChange?.(next);
    },
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    manualSorting: !!manualSorting,
    enableRowSelection: selectable ? (canSelectRow ? (row) => canSelectRow(row.original) : true) : false,
    columnResizeMode: "onChange",
    ...(getRowId ? { getRowId: (r: T) => getRowId(r) } : {}),
    defaultColumn: { size: 140, minSize: 64, maxSize: 640 },
  });

  const root = useRef<HTMLDivElement | null>(null);
  const head = useRef<HTMLDivElement | null>(null);
  const body = useRef<HTMLDivElement | null>(null);
  const leaf = table.getVisibleLeafColumns();
  const fitInput = leaf.map((c) => ({
    id: c.id,
    size: c.getSize(),
    priority: c.columnDef.meta?.priority ?? 2,
    grow: !!c.columnDef.meta?.grow,
    minWidth: c.columnDef.meta?.minWidth,
    fixed: c.id === "__select",
  }));
  const fitKey = JSON.stringify(fitInput);
  const hiddenFor = (width: number) => {
    const fit = fitColumns(fitInput, width, inset ? 48 : 0);
    return `${fit.tight ? "!" : ""}${fit.overflow ? ">" : ""}|${fit.hidden.join(" ")}`;
  };
  const hiddenForRef = useRef(hiddenFor);
  hiddenForRef.current = hiddenFor;
  const [hiddenKey, setHiddenKey] = useState("|");
  useLayoutEffect(() => {
    const el = root.current;
    if (!el) return;
    return observeResize([el], ([e]) => setHiddenKey(hiddenForRef.current(Math.round(e?.contentRect.width ?? 0))));
  }, []);
  useLayoutEffect(() => {
    if (root.current) setHiddenKey(hiddenForRef.current(Math.round(contentWidth(root.current))));
  }, [fitKey]);
  const [mode = "", hiddenIds = ""] = hiddenKey.split("|");
  const tight = mode.includes("!");
  const overflow = mode.includes(">");
  const hidden = useMemo(() => new Set(hiddenIds.split(" ").filter(Boolean)), [hiddenIds]);
  const onHiddenRef = useRef(onHiddenColumnsChange);
  onHiddenRef.current = onHiddenColumnsChange;
  useLayoutEffect(() => {
    onHiddenRef.current?.([...hidden]);
  }, [hidden]);
  const cols = leaf.filter((c) => !hidden.has(c.id));
  const trackMin = (c: (typeof cols)[number]) =>
    c.columnDef.meta?.grow ? (tight ? growMin({ size: c.getSize(), minWidth: c.columnDef.meta.minWidth }) : c.getSize()) : c.getSize();
  const template = cols.map((c) => (c.columnDef.meta?.grow ? `minmax(${trackMin(c)}px, 1fr)` : `${c.getSize()}px`)).join(" ");
  const gridStyle: CSSProperties = { gridTemplateColumns: template, minWidth: cols.reduce((a, c) => a + trackMin(c), 0) };
  const pinEnd = overflow && cols.length > 1 && !cols[cols.length - 1]?.columnDef.meta?.grow;

  const rows = table.getRowModel().rows;
  // A header wider than its table only scrolls sideways; with no rows, the empty state says enough.
  const headless = overflow && rows.length === 0 && !loading && !error;
  const virtual = rows.length > virtualizeAbove;
  const rowHeight = Math.max(ROW_H[density], useCoarsePointer() ? 44 : 0);
  // Finding the scroller reads every ancestor's style and size, which lays the page out, and the virtualizer asks on every
  // render. An ancestor that scrolls keeps scrolling while the table keeps its rows; the page itself is asked again.
  const scroller = useRef<{ rows: number; el: HTMLElement } | null>(null);
  const getScrollElement = () => {
    if (root.current && scroller.current?.rows === rows.length) return scroller.current.el;
    const el = scrollParent(root.current);
    scroller.current = root.current && el && el !== document.scrollingElement ? { rows: rows.length, el } : null;
    return el;
  };
  const scrollMargin = useScrollMargin(body, getScrollElement, rows.length, virtual);
  const headTop = useStickyTop(head);
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement,
    estimateSize: () => rowHeight,
    overscan: 16,
    enabled: virtual,
    scrollMargin,
    // A table that grows past virtualizeAbove (a page of rows loading) is often scrolled already: the virtualizer
    // starts from there, or it writes its default 0 back and the list jumps to the top.
    initialOffset: () => getScrollElement()?.scrollTop ?? 0,
  });

  const cellPad = (i: number) =>
    cn("flex min-w-0 items-center px-12", i === 0 && (inset ? "pl-20" : "max-sm:pl-16"), i === cols.length - 1 && (inset ? "pr-20" : "max-sm:pr-16"));
  const onRaised = inset || raised;
  const stickyCol = (i: number, header = false, on = false) =>
    ((stickyFirstColumn && i === 0) || (pinEnd && i === cols.length - 1)) &&
    cn(
      "sticky z-10",
      header
        ? onRaised
          ? "bg-raised"
          : "bg-panel"
        : on
          ? "bg-inherit"
          : onRaised
            ? "bg-raised group-hover/tr:bg-raised-hover group-active/tr:bg-raised-pressed"
            : "bg-panel group-hover/tr:bg-fill-1 group-active/tr:bg-fill-2",
      i === 0 ? "left-0" : "right-0",
      !inset && !header && "row-rule-pinned",
    );

  const focusable = !!onRowClick || !!selectable;
  const cellRole = focusable ? "gridcell" : "cell";
  const bodyZone = focusable && rows.length > 0 && zone === "body";
  const stop = Math.min(focusRow, Math.max(rows.length - 1, 0));
  const focusLine = (i: number) => {
    if (virtual) virtualizer.scrollToIndex(i, { align: "auto" });
    const line = () => body.current?.querySelector<HTMLElement>(`[data-row-index="${i}"]`);
    const now = line();
    if (now) now.focus();
    else requestAnimationFrame(() => line()?.focus());
  };
  const focusAt = (i: number) => {
    const next = Math.max(0, Math.min(rows.length - 1, i));
    setZone("body");
    setFocusRow(next);
    focusLine(next);
  };

  // A new page pushes a focused Load more out of view, so a page the button asked for takes focus to its first new row.
  // Rows are told apart by id: a sort mixes new rows in with old ones, and live rows can arrive while a page loads.
  const more = useRef<HTMLElement | null>(null);
  const asked = useRef<{ seen: Set<string>; pressed: boolean } | null>(null);
  const [landing, setLanding] = useState<string | null>(null);
  const [said, setSaid] = useState("");
  const seenNow = () => new Set(rows.map((r) => r.id));
  const loadMore = () => {
    asked.current = { seen: seenNow(), pressed: true };
    setSaid("");
    onLoadMore?.();
  };
  const wasLoading = useRef(false);
  const settle = useRef(() => {});
  settle.current = () => {
    const ended = wasLoading.current && !loadingMore;
    wasLoading.current = !!loadingMore;
    if (loadingMore) {
      asked.current = { seen: seenNow(), pressed: asked.current?.pressed ?? false };
      if (!asked.current.pressed) setSaid("");
      return;
    }
    const was = asked.current;
    if (!was) return;
    const fresh = rows.findIndex((r) => !was.seen.has(r.id));
    // A load that ends without new rows failed; rows that come later aren't its page.
    if (fresh < 0 && !ended) return;
    asked.current = null;
    if (fresh < 0) return;
    const added = rows.reduce((n, r) => (was.seen.has(r.id) ? n : n + 1), 0);
    setSaid(
      hasMore
        ? t("dataTable.moreRows", "{count, plural, one {# more row loaded} other {# more rows loaded}}", { count: added })
        : t("dataTable.moreRowsAll", "{count, plural, one {# more row loaded; all rows shown} other {# more rows loaded; all rows shown}}", { count: added }),
    );
    const now = document.activeElement;
    const atMore = !!more.current?.contains(now);
    if (was.pressed && (atMore || !now || now === document.body)) {
      if (focusable) focusAt(fresh);
      else setLanding(rows[fresh]!.id);
    } else if (atMore) more.current?.scrollIntoView({ block: "nearest" });
  };
  useLayoutEffect(() => settle.current(), [loadingMore, rows]);
  const land = useRef(() => {});
  land.current = () => {
    const i = landing === null ? -1 : rows.findIndex((r) => r.id === landing);
    if (i >= 0) focusLine(i);
  };
  useLayoutEffect(() => land.current(), [landing]);

  const focusHead = (i: number) => {
    const targets = headTargets(head.current);
    const target = targets[Math.max(0, Math.min(targets.length - 1, i))];
    if (!target) return false;
    setZone("head");
    setHeadStop(targets.indexOf(target));
    target.focus();
    return true;
  };
  const rovingHead = useRef(() => {});
  rovingHead.current = () => {
    const targets = headTargets(head.current);
    const own = Math.min(headStop, targets.length - 1);
    for (const el of head.current?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? []) {
      const tabindex = targets.indexOf(el) === own && !bodyZone ? "0" : "-1";
      if (el.getAttribute("tabindex") !== tabindex) el.setAttribute("tabindex", tabindex);
    }
  };
  useLayoutEffect(() => rovingHead.current());
  useLayoutEffect(() => {
    const el = head.current;
    if (!el) return;
    const observer = new MutationObserver(() => rovingHead.current());
    observer.observe(el, { subtree: true, childList: true, attributes: true, attributeFilter: ["tabindex"] });
    return () => observer.disconnect();
  }, []);
  useLayoutEffect(() => {
    const el = body.current;
    if (!el || !focusable) return;
    const quiet = () => {
      for (const line of el.querySelectorAll<HTMLElement>("[data-row-index]"))
        for (const w of line.querySelectorAll<HTMLElement>(FOCUSABLE)) if (w.getAttribute("tabindex") !== "-1") w.setAttribute("tabindex", "-1");
    };
    quiet();
    const observer = new MutationObserver(quiet);
    observer.observe(el, { subtree: true, childList: true, attributes: true, attributeFilter: ["tabindex"] });
    return () => observer.disconnect();
  }, [focusable]);
  useScrollFadeX(body, "[role=row]");

  const resizeBy = (columnId: string | undefined, step: number) => {
    const column = columnId ? table.getColumn(columnId) : undefined;
    if (!column?.getCanResize()) return false;
    const min = column.columnDef.minSize ?? 64;
    const max = column.columnDef.maxSize ?? 640;
    table.setColumnSizing((old) => ({ ...old, [column.id]: Math.max(min, Math.min(max, column.getSize() + step)) }));
    return true;
  };
  const onHeadKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.altKey || e.metaKey || e.ctrlKey) return;
    const targets = headTargets(head.current);
    const at = targets.indexOf(e.target as HTMLElement);
    if (at < 0) return;
    const step = { ArrowLeft: -16, ArrowRight: 16 }[e.key];
    if (e.shiftKey) {
      if (step !== undefined && resizeBy((e.target as HTMLElement).closest<HTMLElement>("[role=columnheader]")?.dataset.col, step)) e.preventDefault();
      return;
    }
    const to = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: targets.length - 1 }[e.key];
    if (to !== undefined) {
      e.preventDefault();
      if (to >= 0 && to < targets.length) focusHead(to);
    } else if (e.key === "ArrowDown" && focusable && rows.length) {
      e.preventDefault();
      focusAt(stop);
    }
  };

  const page = () => Math.max(1, Math.floor((getScrollElement()?.clientHeight ?? 400) / rowHeight) - 1);
  const selectRange = (from: number, to: number) => {
    const found = anchor.current ? rows.findIndex((r) => r.id === anchor.current?.id) : -1;
    if (found < 0) anchor.current = { id: rows[from]!.id, base: rowSelection };
    const start = found < 0 ? from : found;
    const next = { ...anchor.current?.base };
    for (const r of rows.slice(Math.min(start, to), Math.max(start, to) + 1)) if (r.getCanSelect()) next[r.id] = true;
    table.setRowSelection(next);
  };
  const onRowKeyDown = (e: KeyboardEvent<HTMLDivElement>, row: Row<T>, i: number) => {
    const line = e.currentTarget;
    const target = e.target as HTMLElement;
    if (target !== line) {
      if (e.altKey || e.metaKey || e.ctrlKey || target.closest(TEXT_ENTRY)) return;
      const widgets = cellWidgets(line);
      const at = widgets.indexOf(target);
      if (at < 0) return;
      // A tooltip trigger prevents Escape's default even while its tooltip is closed; only an open popup keeps the key.
      if (e.key === "Escape" && !target.closest("[data-popup-open], [aria-expanded=true]")) {
        e.preventDefault();
        line.focus();
      } else if (e.defaultPrevented) {
        return;
      } else if (e.key === "ArrowRight" && widgets[at + 1]) {
        e.preventDefault();
        widgets[at + 1]?.focus();
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        (widgets[at - 1] ?? line).focus();
      }
      return;
    }
    if (e.altKey) return;
    if (e.metaKey || e.ctrlKey) {
      if (e.key.toLowerCase() === "a" && selectable && !e.shiftKey) {
        e.preventDefault();
        anchor.current = null;
        table.toggleAllRowsSelected(true);
      }
      return;
    }
    const to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: rows.length - 1, PageDown: i + page(), PageUp: i - page() }[e.key];
    if (to !== undefined) {
      e.preventDefault();
      if (e.key === "ArrowUp" && !e.shiftKey && to < 0 && focusHead(headStop)) return;
      const next = Math.max(0, Math.min(rows.length - 1, to));
      if (e.shiftKey && selectable) selectRange(i, next);
      else anchor.current = null;
      focusAt(next);
    } else if (e.shiftKey) {
      return;
    } else if (e.key === "ArrowRight") {
      const first = cellWidgets(line)[0];
      if (!first) return;
      e.preventDefault();
      first.focus();
    } else if (e.key === "Enter") {
      e.preventDefault();
      onRowClick?.(row.original);
    } else if ((e.key === " " || e.key === "x") && selectable) {
      e.preventDefault();
      anchor.current = null;
      if (row.getCanSelect()) row.toggleSelected();
    } else if (e.key === "Escape" && selectable && Object.keys(rowSelection).length) {
      e.preventDefault();
      anchor.current = null;
      table.toggleAllRowsSelected(false);
    }
  };

  // The virtualizer renders the table again for every scroll event, but a row's cells change only
  // with its data, the columns shown and whether it is active or selected. A row hands back the
  // cells it drew last time, so React skips them instead of drawing every visible row again. They
  // are kept by the row's data, not its Row: new data, such as one row more, makes every Row anew.
  const cellDeps = [columns, cols.map((c) => c.id).join(" "), inset, pinEnd, stickyFirstColumn, onRaised, cellRole];
  const drawn = useRef<{ deps: unknown[]; rows: WeakMap<object, { state: string; cells: ReactNode }> } | null>(null);
  if (!drawn.current || cellDeps.some((d, i) => d !== drawn.current?.deps[i])) drawn.current = { deps: cellDeps, rows: new WeakMap() };
  const drawnRows = drawn.current.rows;

  const renderRow = (row: Row<T>, i: number, style?: CSSProperties) => {
    const active = row.id === activeRowId;
    const selected = !!selectable && row.getIsSelected();
    const on = active || selected;
    const state = `${active} ${selected}`;
    const data: object = Object(row.original) === row.original ? (row.original as object) : row;
    const kept = drawnRows.get(data);
    const cells = kept?.state === state ? kept.cells : drawCells(row, on);
    if (kept?.state !== state) drawnRows.set(data, { state, cells });
    const el = (
      <div
        role="row"
        aria-rowindex={i + 2}
        aria-selected={selectable ? row.getIsSelected() : undefined}
        aria-current={active || undefined}
        data-active={active || undefined}
        data-fresh={freshRowIds?.has(row.id) || undefined}
        data-row-index={i}
        {...(forceRow && i === 0 ? { "data-force": forceRow } : {})}
        tabIndex={focusable ? (bodyZone && i === stop ? 0 : -1) : landing === row.id ? -1 : undefined}
        {...(landing === row.id ? { onBlur: () => setLanding(null) } : {})}
        onFocus={(e) => {
          if (e.target !== e.currentTarget) return;
          setZone("body");
          if (i !== focusRow) setFocusRow(i);
        }}
        onClick={(e) => {
          anchor.current = null;
          if ((e.target as HTMLElement).closest("button, a, [role=checkbox]") || selectsText(e.currentTarget)) return;
          onRowClick?.(row.original);
        }}
        onKeyDown={(e) => onRowKeyDown(e, row, i)}
        style={{ ...gridStyle, ...style }}
        className={cn(
          "group/tr grid w-full text-body text-fg transition-control focus-ring-inset",
          !inset && "row-rule",
          KAESO_DATA_TABLE_VARIANTS.density[density].classes,
          onRowClick && "cursor-pointer",
          rowTone(onRaised, on),
          "data-fresh:animate-row-fresh",
          // A virtual row's place is its transform; animating it makes rows glide whenever the list re-measures.
          style?.transform !== undefined && "[transition-property:background-color,color,box-shadow,opacity]",
          "forced-colors:data-active:outline-2 forced-colors:data-active:-outline-offset-2 forced-colors:data-active:outline-solid",
        )}
      >
        {cells}
      </div>
    );
    if (!rowMenu) return <div key={row.id}>{el}</div>;
    return (
      <ContextMenu key={row.id}>
        <ContextMenu.Trigger>{el}</ContextMenu.Trigger>
        <ContextMenu.Content>{rowMenu(row.original)}</ContextMenu.Content>
      </ContextMenu>
    );
  };

  function drawCells(row: Row<T>, on: boolean) {
    return row
      .getVisibleCells()
      .filter((c) => !hidden.has(c.column.id))
      .map((cell, i) => {
        const meta = cell.column.columnDef.meta;
        const content = flexRender(cell.column.columnDef.cell, cell.getContext());
        const raw = cell.getValue();
        const text = meta?.text ? meta.text(row.original, format) : typeof raw === "string" ? raw : undefined;
        const tone = meta?.tone?.(row.original);
        return (
          <div
            key={cell.id}
            role={cellRole}
            className={cn(
              cellPad(i),
              meta?.align === "end" && "justify-end text-right tabular",
              meta?.mono && "mono text-small",
              tone && STATUS_TONE_TEXT[tone],
              stickyCol(i, false, on),
            )}
          >
            {text !== undefined && typeof content !== "object" ? (
              <Text truncate tone={tone ?? "default"} className={cn("min-w-0", meta?.mono && "text-small")} mono={!!meta?.mono}>
                {text}
              </Text>
            ) : cell.column.id === "__select" ? (
              <span className="flex">{content}</span>
            ) : (
              <TruncatedText className={cn("min-w-0 cell-fit", meta?.grow && "flex-1")}>{content}</TruncatedText>
            )}
          </div>
        );
      });
  }

  const header = (h: ReturnType<typeof table.getHeaderGroups>[number]["headers"][number], i: number) => {
    const meta = h.column.columnDef.meta;
    const sortable = h.column.getCanSort();
    const resizable = h.column.getCanResize();
    const dir = h.column.getIsSorted();
    const label = flexRender(h.column.columnDef.header, h.getContext());
    const content = (
      <>
        {sortable ? (
          <button
            type="button"
            onClick={h.column.getToggleSortingHandler()}
            className={cn(
              "relative -mx-6 inline-flex h-28 min-w-0 cursor-pointer items-center gap-4 rounded-pill px-6 text-caption font-medium transition-control focus-ring tap-target",
              onRaised ? "hover:bg-raised-hover active:bg-raised-pressed" : "hover:bg-fill-1 active:bg-fill-2",
              "hover:text-fg",
              dir ? "text-fg" : "text-fg-secondary",
              meta?.align === "end" && "flex-row-reverse",
            )}
          >
            <TruncatedText>{label}</TruncatedText>
            <Icon
              icon={dir === "desc" ? icons.chevronDown : icons.chevronUp}
              size="xs"
              className={cn("shrink-0 transition-control", dir ? "opacity-100" : "opacity-0 group-hover/th:opacity-60")}
            />
          </button>
        ) : (
          <TruncatedText className="text-caption font-medium text-fg-secondary">{label}</TruncatedText>
        )}
        {resizable && (
          <div
            role="separator"
            aria-orientation="vertical"
            aria-label={t("dataTable.resizeColumn", "Resize column")}
            aria-valuenow={h.column.getSize()}
            aria-valuemin={h.column.columnDef.minSize ?? 64}
            aria-valuemax={h.column.columnDef.maxSize ?? 640}
            tabIndex={-1}
            onMouseDown={h.getResizeHandler()}
            onTouchStart={h.getResizeHandler()}
            onDoubleClick={() => h.column.resetSize()}
            className="absolute inset-y-0 -right-8 z-10 w-16 cursor-col-resize after:absolute after:inset-y-8 after:right-8 after:w-1 after:bg-transparent after:transition-control group-hover/th:after:bg-line-strong sm:coarse:after:bg-line focus-ring-inset"
          />
        )}
      </>
    );
    return (
      <div
        key={h.id}
        role="columnheader"
        data-col={h.column.id}
        aria-sort={dir === "asc" ? "ascending" : dir === "desc" ? "descending" : sortable ? "none" : undefined}
        className={cn("group/th relative", cellPad(i), meta?.align === "end" && "justify-end", stickyCol(i, true), stickyCol(i, true) && "rule-b")}
      >
        {resizable ? (
          <ContextMenu>
            <ContextMenu.Trigger className={cn("flex min-w-0 flex-1 items-center self-stretch", meta?.align === "end" && "justify-end")}>
              {content}
            </ContextMenu.Trigger>
            <ContextMenu.Content>
              <ContextMenu.Item onClick={() => resizeBy(h.column.id, 32)}>{t("dataTable.widenColumn", "Widen column")}</ContextMenu.Item>
              <ContextMenu.Item onClick={() => resizeBy(h.column.id, -32)}>{t("dataTable.narrowColumn", "Narrow column")}</ContextMenu.Item>
              <ContextMenu.Item onClick={() => h.column.resetSize()}>{t("dataTable.resetWidth", "Reset width")}</ContextMenu.Item>
            </ContextMenu.Content>
          </ContextMenu>
        ) : (
          content
        )}
      </div>
    );
  };

  return (
    <div
      ref={(e) => {
        root.current = e;
        if (typeof ref === "function") ref(e);
        else if (ref) (ref as { current: HTMLDivElement | null }).current = e;
      }}
      className={cn("relative w-full min-w-0", !inset && (padded ? "max-sm:-mx-16 max-sm:w-auto" : "px-gutter max-sm:px-0"), className)}
    >
      <div
        role={focusable ? "grid" : "table"}
        aria-label={ariaLabel}
        aria-rowcount={rows.length + (headless ? 0 : 1)}
        aria-multiselectable={selectable || undefined}
        aria-busy={loading || undefined}
        className={cn("w-full overflow-clip", inset && "rounded-group bg-raised shadow-xs")}
      >
        <div
          ref={head}
          role="rowgroup"
          hidden={headless}
          className={cn("sticky top-0 z-20 overflow-hidden", onRaised ? "bg-raised" : "bg-panel", listOnPhone && "max-sm:sr-only")}
          {...(headTop ? { style: { top: headTop } } : {})}
          onKeyDown={onHeadKeyDown}
          onFocus={(e) => {
            const at = headTargets(head.current).indexOf(e.target as HTMLElement);
            if (at < 0) return;
            anchor.current = null;
            setZone("head");
            setHeadStop(at);
          }}
          onScroll={(e) => {
            if (body.current && body.current.scrollLeft !== e.currentTarget.scrollLeft) body.current.scrollLeft = e.currentTarget.scrollLeft;
          }}
        >
          {table.getHeaderGroups().map((hg) => (
            <div key={hg.id} role="row" aria-rowindex={1} className="grid h-36 rule-b" style={gridStyle}>
              {hg.headers.filter((h) => !hidden.has(h.column.id)).map(header)}
            </div>
          ))}
        </div>
        <div
          ref={body}
          role="rowgroup"
          className="overflow-x-auto overscroll-x-contain scrollbar-quiet scroll-fade-x"
          onScroll={(e) => {
            if (head.current && head.current.scrollLeft !== e.currentTarget.scrollLeft) head.current.scrollLeft = e.currentTarget.scrollLeft;
          }}
        >
          {error ? (
            <div role="row">
              <div role={cellRole} aria-colspan={cols.length} className="block">
                <div className={cn(!inset && "max-sm:px-16")}>
                  <GutterContent>
                    <Empty
                      size="compact"
                      tone="error"
                      title={typeof error === "string" ? error : t("dataTable.loadFailed", "Couldn't load these rows")}
                      {...(onRetry ? {} : { description: t("dataTable.reloadToRetry", "Reload the page to try again.") })}
                      actions={
                        onRetry && (
                          <Button size="sm" leadingIcon={icons.retry} onClick={onRetry}>
                            {t("dataTable.tryAgain", "Try again")}
                          </Button>
                        )
                      }
                    />
                  </GutterContent>
                </div>
              </div>
            </div>
          ) : loading && rows.length === 0 ? (
            Array.from({ length: 8 }, (_, r) => (
              <div key={r} role="row" className={cn("grid", KAESO_DATA_TABLE_VARIANTS.density[density].classes)} style={gridStyle}>
                {cols.map((c, i) => (
                  <div key={c.id} role={cellRole} className={cn(cellPad(i), c.columnDef.meta?.align === "end" && "justify-end")}>
                    <Skeleton shape="line" style={{ width: `${40 + ((r * 7 + i * 13) % 45)}%` }} />
                  </div>
                ))}
              </div>
            ))
          ) : rows.length === 0 ? (
            <div role="row">
              <div role={cellRole} aria-colspan={cols.length} className="block">
                <GutterContent>
                  {inset || !padded
                    ? ghostAround(
                        GHOST_ROWS.slice(0, inset ? 3 : 10).map((r, _, all) => (
                          <div
                            key={r}
                            aria-hidden
                            className={cn("grid", !inset && "row-rule", KAESO_DATA_TABLE_VARIANTS.density[density].classes)}
                            style={{ ...gridStyle, opacity: ghostOpacity(r, all.length) }}
                          >
                            {cols.map((c, i) => (
                              <div key={c.id} className={cn(cellPad(i), c.columnDef.meta?.align === "end" && "justify-end")}>
                                <span className="h-8 rounded-bar bg-fill-2" style={{ width: `${30 + ((r * 7 + i * 13) % 40)}%` }} />
                              </div>
                            ))}
                          </div>
                        )),
                        <div className={cn(!inset && "max-sm:px-16")}>{empty ?? <Empty title={t("dataTable.noRows", "No rows")} />}</div>,
                      )
                    : (empty ?? <Empty size="compact" title={t("dataTable.noRows", "No rows")} />)}
                </GutterContent>
              </div>
            </div>
          ) : virtual ? (
            <div className="relative" style={{ height: virtualizer.getTotalSize() }}>
              {virtualizer.getVirtualItems().map((v) =>
                renderRow(rows[v.index]!, v.index, {
                  position: "absolute",
                  top: 0,
                  left: 0,
                  transform: `translateY(${Math.round(v.start - scrollMargin)}px)`,
                }),
              )}
            </div>
          ) : (
            rows.map((r, i) => renderRow(r, i))
          )}
        </div>
      </div>
      <Pagination ref={more} variant="load-more" hasMore={!!hasMore} loading={loadingMore} {...(onLoadMore ? { onLoadMore: loadMore } : {})} />
      {onLoadMore && (
        <span role="status" className="sr-only">
          {said}
        </span>
      )}
    </div>
  );
}

const DataTableBase = forwardRef(DataTableInner);
DataTableBase.displayName = "DataTable";
export const DataTable = DataTableBase as unknown as <T>(
  p: DataTableProps<T> & { ref?: React.Ref<HTMLDivElement> | undefined },
) => ReturnType<typeof DataTableInner>;
