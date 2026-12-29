import {
  createContext,
  forwardRef,
  useCallback,
  useContext,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
} from "react";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { figures } from "../../utils/figures.js";
import { InsetContent, useGutterPadded, useInset } from "../../utils/inset.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon, type IconData } from "../icon/icon.js";
import { Button } from "../button/button.js";
import { Text } from "../text/text.js";
import { TruncatedText } from "../text/truncated.js";
import { Skeleton } from "../skeleton/skeleton.js";
import { GHOSTS, cardRow, ghostAround, ghostOpacity } from "../empty/ghost.js";
import { scrollParent } from "../../hooks/scroll-parent.js";
import { useLayoutWidth } from "../../hooks/use-layout-width.js";
import { useCoarsePointer } from "../../hooks/use-coarse-pointer.js";
import { createPortal } from "react-dom";
import { usePortalContainer } from "../../utils/portal-context.js";
import { lazyModule, useLazyModuleRetried } from "../../utils/lazy-module.js";
import { selectsText } from "../../utils/selects-text.js";
import { MoreRows } from "../data-table/more-rows.js";
import { rowTone } from "../data-table/row-tone.js";
import { RowCheckbox } from "./row-checkbox.js";
import { useUiText } from "../../i18n/context.js";
import { useCompact } from "../../hooks/use-compact.js";
import { useHydrating } from "../../hooks/use-hydrating.js";

const virtualRows = lazyModule(() => import("./virtual-rows.js"), { base: () => import.meta.url });

export const KAESO_LIST_VARIANTS = {
  density: {
    default: { classes: "h-44", description: "44px rows (default)" },
    compact: { classes: "h-36 coarse:h-44", description: "36px rows; 44px with a coarse pointer" },
    comfortable: {
      classes: "min-h-64 py-10",
      description: "64px rows of two lines, for people and events; on a phone the badges stand over the date at the row's end",
    },
  },
} as const;
export const KAESO_LIST_DEFAULT_VARIANTS = { density: "default" } as const;

export interface ListItemData {
  id: string;
  title: ReactNode;
  textValue?: string | undefined;
  subtitle?: ReactNode | undefined;
  /** A quiet line under the title and the subtitle beside it, in a row no taller for it; a phone's row, which has its second line already, leaves it out. */
  note?: ReactNode | undefined;
  glyph?: ReactNode | undefined;
  leading?: ReactNode | undefined;
  displayId?: string | undefined;
  meta?: ReactNode | undefined;
  date?: ReactNode | undefined;
  avatar?: ReactNode | undefined;
  actions?: ReactNode | undefined;
  /** What sets the row apart, such as a badge or a status: beside the title, or on the line under it where the list is too narrow for columns. */
  badges?: ReactNode | undefined;
  /** A second value in a column of its own, such as the name programs use; where the list is too narrow for the column it is the line under the title. */
  column?: ReactNode | undefined;
  /** A control that always stands at the row's end, such as a switch, in one column with the group's own. */
  end?: ReactNode | undefined;
  children?: ListItemData[] | undefined;
  disabled?: boolean | undefined;
  /** `false` keeps this row plain in a list whose rows open something, such as the one that names what the rows under it share. */
  opens?: boolean | undefined;
}

export interface ListGroup {
  id: string;
  title: ReactNode;
  glyph?: ReactNode | undefined;
  /** How many rows it has, by default those given; `false` where the title says it already. */
  count?: number | false | undefined;
  items: ListItemData[];
  onAdd?: (() => void) | undefined;
  addLabel?: string | undefined;
  actions?: ReactNode | undefined;
  defaultCollapsed?: boolean | undefined;
  /** A picture or mark: the head becomes a line of its own, as high as two lines of text and pressed anywhere to fold. */
  leading?: ReactNode | undefined;
  /** With `leading`: what state the group is in, beside its title; a link in it can be pressed for itself. */
  state?: ReactNode | undefined;
  /** With `leading`: its figure, over the rows' dates. */
  date?: ReactNode | undefined;
  /** With `leading`: one control for the whole group, over the rows' own. */
  end?: ReactNode | undefined;
}

type Flat = { kind: "header"; group: ListGroup; key: string } | { kind: "row"; item: ListItemData; depth: 0 | 1; lastChild: boolean; key: string };

/** The shape of the rows a list draws before it has any: faint ones behind the message of an empty list, moving ones while it loads. */
export interface ListGhost {
  /** A second line of text beside or under the title, as most rows have (default). */
  subtitle?: boolean | undefined;
  /** How many badges a row carries before its date. */
  meta?: number | undefined;
  /** A date at the row's end (default). */
  date?: boolean | undefined;
  /** A picture or mark before the title. */
  leading?: boolean | undefined;
  /** The groups' heads carry a mark. */
  marks?: boolean | undefined;
  /** A control at each row's end. */
  end?: boolean | undefined;
}

export interface ListHeadings {
  title?: ReactNode | undefined;
  column?: ReactNode | undefined;
  end?: ReactNode | undefined;
  meta?: ReactNode | undefined;
  date?: ReactNode | undefined;
  /** What the figures at the end of a phone's rows are, such as "Cost, 30 days"; a phone draws no headings without it. */
  phone?: ReactNode | undefined;
}

export interface ListProps {
  items?: ListItemData[] | undefined;
  groups?: ListGroup[] | undefined;
  headings?: ListHeadings | undefined;
  onOpen?: ((item: ListItemData) => void) | undefined;
  activeRowId?: string | undefined;
  selectable?: boolean | undefined;
  selectOnLeading?: boolean | undefined;
  fillSelected?: boolean | undefined;
  wrapTitle?: boolean | undefined;
  selected?: Set<string> | undefined;
  onSelectedChange?: ((selected: Set<string>) => void) | undefined;
  idWidth?: 48 | 64 | 80 | 96 | 120 | undefined;
  density?: keyof typeof KAESO_LIST_VARIANTS.density | undefined;
  wrapSubtitle?: boolean | undefined;
  keepSubtitle?: boolean | undefined;
  stackOnPhone?: boolean | undefined;
  inset?: boolean | undefined;
  columnWidth?: number | undefined;
  collapsed?: ReadonlySet<string> | undefined;
  onCollapsedChange?: ((collapsed: Set<string>) => void) | undefined;
  virtualizeAbove?: number | undefined;
  selectionActions?: ReactNode | undefined;
  selectionBar?: boolean | undefined;
  loading?: boolean | undefined;
  hasMore?: boolean | undefined;
  loadingMore?: boolean | undefined;
  onLoadMore?: (() => void) | undefined;
  empty?: ReactNode | undefined;
  ghost?: ListGhost | false | undefined;
  "aria-label": string;
  className?: string | undefined;
  "data-force-row"?: string | undefined;
}

const ID_W = { 48: "w-48", 64: "w-64", 80: "w-80", 96: "w-96", 120: "w-120" } as const;

// On a phone a row runs from edge to edge, its text on the gutter: inside content that pads itself, it takes that padding back.
const pageRow = (padded: boolean) => (padded ? "px-0 max-sm:-mx-16" : "px-gutter max-sm:px-0");

const NARROW = 520;
// What a title needs beside a column of its own: with less it is cut so early that the line under it is the better place.
const TITLE_ROOM = 760;
const FOCUSABLE = "a[href], button, input, select, textarea, [tabindex], [contenteditable=true]";
const TEXT_ENTRY = "input:not([type=checkbox]):not([type=radio]), textarea, select, [contenteditable=true]";

function removeWidgetsFromTabOrder(root: HTMLElement) {
  for (const line of root.querySelectorAll<HTMLElement>("[role=row]")) {
    const primary = line.querySelector("[data-index]");
    if (!primary) continue;
    for (const widget of line.querySelectorAll<HTMLElement>(FOCUSABLE)) {
      if (widget !== primary && widget.getAttribute("tabindex") !== "-1") widget.setAttribute("tabindex", "-1");
    }
  }
}

export const List = forwardRef<HTMLDivElement, ListProps>(function List(
  {
    items,
    groups,
    headings,
    onOpen,
    activeRowId,
    selectable,
    selectOnLeading,
    fillSelected = true,
    wrapTitle = false,
    selected: selectedProp,
    onSelectedChange,
    idWidth,
    density = "default",
    wrapSubtitle = false,
    keepSubtitle = false,
    stackOnPhone = false,
    inset: insetProp,
    columnWidth = 200,
    collapsed: collapsedProp,
    onCollapsedChange,
    virtualizeAbove = 100,
    selectionActions,
    selectionBar = true,
    loading,
    hasMore,
    loadingMore,
    onLoadMore,
    empty,
    ghost = {},
    className,
    "aria-label": ariaLabel,
    "data-force-row": forceRow,
  },
  ref,
) {
  const insetContext = useInset();
  const inset = insetProp ?? insetContext;
  const padded = useGutterPadded();
  const [selectedInner, setSelectedInner] = useState<Set<string>>(new Set());
  const selected = selectedProp ?? selectedInner;
  const setSelected = useCallback(
    (s: Set<string>) => {
      if (!selectedProp) setSelectedInner(s);
      onSelectedChange?.(s);
    },
    [selectedProp, onSelectedChange],
  );
  const [collapsedInner, setCollapsedInner] = useState<ReadonlySet<string>>(() => new Set((groups ?? []).filter((g) => g.defaultCollapsed).map((g) => g.id)));
  const collapsed = collapsedProp ?? collapsedInner;
  const setCollapsed = (s: Set<string>) => {
    if (!collapsedProp) setCollapsedInner(s);
    onCollapsedChange?.(s);
  };
  const [active, setActive] = useState(-1);
  const [anchor, setAnchor] = useState<number | null>(null);
  const root = useRef<HTMLDivElement | null>(null);
  // A new ref on every render is detached until after the rows' layout effects, which would find no scroll parent and
  // measure against the page instead.
  const refs = useMemo(() => mergeRefs(root, ref), [ref]);
  const bar = useRef<HTMLDivElement | null>(null);
  const width = useLayoutWidth(root);
  const phone = useCompact();
  const narrow = phone || (!!width && width < NARROW);
  const columned = !narrow && (!width || width >= TITLE_ROOM + columnWidth);

  const flat = useMemo<Flat[]>(() => {
    const rows = (list: ListItemData[]): Flat[] =>
      list.flatMap((item) => [
        { kind: "row" as const, item, depth: 0 as const, lastChild: false, key: item.id },
        ...(item.children ?? []).map((c, i, a) => ({ kind: "row" as const, item: c, depth: 1 as const, lastChild: i === a.length - 1, key: c.id })),
      ]);
    if (groups) return groups.flatMap((g) => [{ kind: "header" as const, group: g, key: `h-${g.id}` }, ...(collapsed.has(g.id) ? [] : rows(g.items))]);
    return rows(items ?? []);
  }, [items, groups, collapsed]);
  const rowKeys = useMemo(() => flat.flatMap((f) => (f.kind === "row" ? [f.key] : [])), [flat]);
  const firstRow = flat.findIndex((f) => f.kind === "row");
  const marked = !!groups?.some((g) => g.leading);
  const dated = (groups?.some((g) => g.date !== undefined) ?? false) || flat.some((f) => f.kind === "row" && f.item.date !== undefined);
  const ended = (groups?.some((g) => g.end) ?? false) || flat.some((f) => f.kind === "row" && !!f.item.end);
  const acted = !narrow && flat.some((f) => f.kind === "row" && !!f.item.actions);
  const none = groups ? groups.every((g) => g.items.length === 0) : (items ?? []).length === 0;
  // An empty list on a page draws faint rows around its message; in a card it is the card's one row, and in a sheet or a dialog it stands alone.
  const ghosted = none && !!empty && !loading && !!ghost && !inset && !padded;
  const headable = !!headings && (!narrow || (phone && !!headings.phone));
  const headed = headable && (!none || ghosted);
  const shape: RowShape = {
    ...(ghost || undefined),
    density,
    card: inset,
    narrow,
    two: density === "comfortable" || inset || narrow || (headings?.column !== undefined && !columned),
  };

  const virtual = flat.length > virtualizeAbove;
  const coarse = useCoarsePointer();
  // A finger has no hover, so there the box always stands, in a column of its own and in place of the picture.
  const boxColumn = !!selectable && !(selectOnLeading && !coarse);
  const estimateSize = (i: number) => {
    const f = flat[i];
    if (f?.kind === "header") return f.group.leading ? (narrow ? 64 : 56) : i === 0 ? 36 : 52;
    if (f && (f.item.column !== undefined || f.item.badges) && !columned && !narrow && density !== "comfortable") return 56;
    return phone && !wrapSubtitle && !stackOnPhone ? 56 : narrow || density === "comfortable" ? 64 : density === "compact" && !coarse ? 36 : 44;
  };
  const [rowsModule, retryRows] = useLazyModuleRetried(virtualRows, virtual);
  const VirtualRows = rowsModule?.VirtualRows;
  const scrollTo = useRef<((index: number) => void) | null>(null);

  if (active >= flat.length) setActive(-1);
  const tabStop = active >= 0 ? active : flat.length ? 0 : -1;
  const focusLine = (i: number) => {
    setActive(i);
    if (virtual) scrollTo.current?.(i);
    const line = () => root.current?.querySelector<HTMLElement>(`[data-index="${i}"]`);
    const reach = (el: HTMLElement | null | undefined) => {
      if (!el) return;
      el.focus();
      clearOfBar(el, bar.current);
    };
    // A long list draws the line only once it has scrolled there, which can take more than one frame.
    let frames = 6;
    const look = () => {
      const now = line();
      if (now) reach(now);
      else if (frames-- > 0) requestAnimationFrame(look);
    };
    look();
  };
  // The line focus was last in. When an action takes that line out of the list (a key disabled
  // under Active, an item archived), focus would fall to the page, also when the row's menu or its
  // confirmation closes after the line has gone; it moves to the line that took its place instead.
  const lastFocus = useRef<{ key: string; index: number } | null>(null);
  useLayoutEffect(() => {
    const last = lastFocus.current;
    if (!last || flat.some((f) => f.key === last.key)) return;
    lastFocus.current = null;
    if (!flat.length) return;
    const index = Math.min(last.index, flat.length - 1);
    if (document.activeElement === document.body) return focusLine(index);
    // Still in the confirmation, which is closing: it would hand focus back to the row, now gone.
    const layer = document.activeElement?.closest("[role=dialog], [role=alertdialog]");
    if (!layer) return;
    const until = performance.now() + 2000;
    const wait = () => {
      if (document.activeElement === document.body) {
        if (root.current?.isConnected) focusLine(index);
      } else if (layer.contains(document.activeElement) && performance.now() < until) requestAnimationFrame(wait);
    };
    requestAnimationFrame(wait);
  });
  // Each row lays itself out, so a date wider than the column's minimum, or actions only some rows have, would push that
  // row's badges out of line with the others'. Rows scrolled into a long list and dates that change on their own are
  // watched, and the widths only grow until the rows change.
  useLayoutEffect(() => {
    const el = root.current;
    if (!el) return;
    const columns = (["date", "actions", "end"] as const).filter((c) => !narrow && { date: dated, actions: acted, end: ended }[c]);
    for (const c of ["date", "actions", "end"] as const) if (!columns.includes(c)) el.style.removeProperty(`--k-list-${c}`);
    if (!columns.length) return;
    const widest = { date: 0, actions: 0, end: 0 };
    const measure = () => {
      for (const c of columns) {
        for (const d of el.querySelectorAll<HTMLElement>(`[data-list-${c}]`)) widest[c] = Math.max(widest[c], d.getBoundingClientRect().width);
        const next = widest[c] ? `${Math.ceil(widest[c])}px` : "";
        if (el.style.getPropertyValue(`--k-list-${c}`) !== next) el.style.setProperty(`--k-list-${c}`, next);
      }
    };
    measure();
    const watch = new MutationObserver(measure);
    watch.observe(el, { childList: true, subtree: true, characterData: true });
    let live = true;
    void document.fonts?.ready.then(() => live && measure());
    return () => {
      live = false;
      watch.disconnect();
    };
  }, [flat, narrow, dated, acted, ended]);
  // A list that grows past `virtualizeAbove`, or falls below it, as folding a group can do, is drawn anew: the line that had focus
  // gets it back.
  const drawn = virtual ? (VirtualRows ? "virtual" : "first") : "all";
  const wasDrawn = useRef(drawn);
  useLayoutEffect(() => {
    if (wasDrawn.current === drawn) return;
    wasDrawn.current = drawn;
    // Only what had focus until now: one that was left long ago would pull the page back to it.
    const at = lastFocus.current ? flat.findIndex((f) => f.key === lastFocus.current?.key) : -1;
    if (at >= 0 && document.activeElement === document.body) focusLine(at);
  });
  useLayoutEffect(() => {
    const el = root.current;
    if (!el) return;
    removeWidgetsFromTabOrder(el);
    const observer = new MutationObserver(() => removeWidgetsFromTabOrder(el));
    observer.observe(el, { subtree: true, childList: true, attributes: true, attributeFilter: ["tabindex"] });
    return () => observer.disconnect();
  }, []);
  const toggle = (id: string) => {
    const s = new Set(selected);
    if (s.has(id)) s.delete(id);
    else s.add(id);
    setSelected(s);
  };
  const enabledIds = (lines: Flat[]) => lines.flatMap((f) => (f.kind === "row" && !f.item.disabled ? [f.item.id] : []));
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const target = e.target as HTMLElement;
    if (!e.currentTarget.contains(target) || target.closest(TEXT_ENTRY)) return;
    const line = target.closest<HTMLElement>("[role=row]");
    const primary = line?.querySelector<HTMLElement>("[data-index]");
    if (!line || !primary) return;
    const onPrimary = target === primary;
    // A tooltip trigger prevents Escape's default even while its tooltip is still closed; only an open popup keeps the key.
    if (e.key === "Escape" && !onPrimary && !e.altKey && !e.metaKey && !e.ctrlKey && !target.closest("[data-popup-open], [aria-expanded=true]")) {
      e.preventDefault();
      primary.focus();
      return;
    }
    if (e.defaultPrevented) return;
    const index = Number(primary.dataset.index);
    const f = flat[index];
    const row = f?.kind === "row" ? f.item : undefined;
    if (e.altKey) return;
    if (e.metaKey || e.ctrlKey) {
      if (e.key.toLowerCase() === "a" && selectable && !e.shiftKey) {
        e.preventDefault();
        setSelected(new Set(enabledIds(flat)));
      }
      return;
    }
    const moveTo = (next: number) => {
      e.preventDefault();
      if (e.shiftKey && selectable) {
        const from = anchor ?? index;
        setAnchor(from);
        const s = new Set(selected);
        enabledIds(flat.slice(Math.min(from, next), Math.max(from, next) + 1)).forEach((id) => s.add(id));
        setSelected(s);
      } else setAnchor(null);
      focusLine(next);
    };
    const widgets = () =>
      [...line.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
        (w) => w !== primary && !w.closest("[role=checkbox], [aria-hidden=true], [hidden]") && !w.matches(":disabled, input[type=checkbox]"),
      );
    if (e.key === "ArrowDown" || (e.key === "j" && !e.shiftKey)) moveTo(Math.min(flat.length - 1, index + 1));
    else if (e.key === "ArrowUp" || (e.key === "k" && !e.shiftKey)) moveTo(Math.max(0, index - 1));
    else if (e.key === "Home") moveTo(0);
    else if (e.key === "End") moveTo(flat.length - 1);
    else if (e.key === "ArrowRight" || e.key === "ArrowLeft") {
      const list = widgets();
      const at = onPrimary ? -1 : list.indexOf(target);
      const next = e.key === "ArrowRight" ? list[at + 1] : at > 0 ? list[at - 1] : at === 0 ? primary : undefined;
      if (!next) return;
      e.preventDefault();
      next.focus();
    } else if (!onPrimary || !row || e.shiftKey) {
      return;
    } else if ((e.key === " " || e.key === "x") && selectable) {
      e.preventDefault();
      if (!row.disabled) toggle(row.id);
    } else if (e.key === "Enter") {
      e.preventDefault();
      if (!row.disabled && row.opens !== false) onOpen?.(row);
    } else if (e.key === "Escape" && selectable && selected.size) {
      setSelected(new Set());
    }
  };
  const selecting = selected.size > 0;
  useLayoutEffect(() => {
    const focused = document.activeElement;
    if (selecting && focused instanceof HTMLElement && root.current?.contains(focused)) clearOfBar(focused, bar.current);
  }, [selecting]);
  const fold = (id: string) => {
    const s = new Set(collapsed);
    if (s.has(id)) s.delete(id);
    else s.add(id);
    setCollapsed(s);
  };
  const render = (f: Flat, i: number) =>
    f.kind === "header" && f.group.leading ? (
      <MarkedHeader
        key={f.key}
        group={f.group}
        collapsed={collapsed.has(f.group.id)}
        onToggle={() => fold(f.group.id)}
        narrow={narrow}
        stacked={narrow || (headings?.column !== undefined && !columned)}
        dated={dated && !narrow}
        ended={ended}
        index={i}
        active={i === tabStop}
        onFocus={() => setActive(i)}
      />
    ) : f.kind === "header" ? (
      <GroupHeader
        key={f.key}
        title={f.group.title}
        glyph={f.group.glyph}
        count={f.group.count === false ? undefined : (f.group.count ?? f.group.items.length)}
        collapsed={collapsed.has(f.group.id)}
        onToggle={() => fold(f.group.id)}
        onAdd={f.group.onAdd}
        addLabel={f.group.addLabel}
        actions={f.group.actions}
        indent={boxColumn}
        first={i === 0}
        index={i}
        active={i === tabStop}
        onFocus={() => setActive(i)}
      />
    ) : (
      <ListRow
        key={f.key}
        index={i}
        item={f.item}
        depth={f.depth}
        lastChild={f.lastChild}
        idWidth={idWidth}
        density={density}
        wrapSubtitle={wrapSubtitle}
        keepSubtitle={keepSubtitle}
        narrow={narrow}
        phone={phone && !stackOnPhone}
        dated={dated}
        acted={acted}
        ended={ended}
        columnWidth={columned ? columnWidth : undefined}
        underMark={marked && !narrow}
        active={i === tabStop}
        selected={selected.has(f.item.id)}
        current={f.item.id === activeRowId}
        selectable={!!selectable}
        fillSelected={fillSelected}
        wrapTitle={wrapTitle && phone}
        selectOnLeading={selectOnLeading ? (coarse ? "instead" : "over") : undefined}
        selecting={selecting}
        onSelect={() => toggle(f.item.id)}
        onOpen={onOpen && f.item.opens !== false ? () => onOpen(f.item) : undefined}
        onFocus={() => setActive(i)}
        {...(forceRow && i === firstRow ? { "data-force": forceRow } : {})}
      />
    );

  return (
    <InsetContent inset={inset}>
      <Headed.Provider value={headed}>
        <div
          ref={refs}
          role="grid"
          aria-label={ariaLabel}
          aria-rowcount={flat.length ? flat.length + (headed ? 1 : 0) : undefined}
          aria-multiselectable={selectable || undefined}
          aria-busy={loading || undefined}
          onKeyDown={(e) => {
            retryRows();
            onKeyDown(e);
          }}
          onPointerEnter={retryRows}
          onPointerDown={retryRows}
          onFocus={(e) => {
            retryRows();
            // A row's menu or dialog is a portal: its focus events reach here through React, not the page.
            if (!e.currentTarget.contains(e.target)) return;
            const index = Number((e.target as HTMLElement).closest("[role=row]")?.querySelector<HTMLElement>("[data-index]")?.dataset.index);
            const f = flat[index];
            lastFocus.current = f ? { key: f.key, index } : null;
          }}
          onBlur={(e) => {
            // Focus that goes to nothing (a click on the page) has left the list. Focus that goes to
            // another element may be in the row's menu or dialog, which hands it back to the row when it closes.
            if (e.currentTarget.contains(e.target) && !e.relatedTarget) lastFocus.current = null;
          }}
          onWheel={retryRows}
          className={cn("relative flex flex-col outline-none", inset && "overflow-hidden rounded-group bg-raised shadow-xs first:mt-16", className)}
        >
          {headed && (
            <Headings
              headings={phone ? { title: headings.title, meta: headings.phone } : headings}
              dated={!phone && (dated || (ghosted && ghost.date !== false))}
              acted={acted}
              ended={ended || (ghosted && !!ghost.end)}
              columnWidth={columned ? columnWidth : undefined}
              selectable={boxColumn}
            />
          )}
          {loading && (none || flat.length === 0) ? (
            <LoadingRows shape={shape} headed={headable} grouped={!!groups} />
          ) : none && empty ? (
            <div role="row">
              <div role="gridcell">
                {ghosted
                  ? ghostAround(shapedRows(shape, GHOSTS.length, padded, true), <div className="max-sm:px-16">{empty}</div>)
                  : inset
                    ? cardRow(empty)
                    : empty}
              </div>
            </div>
          ) : null}
          {(loading && (none || flat.length === 0)) || (none && empty) ? null : virtual && VirtualRows ? (
            <VirtualRows
              count={flat.length}
              estimateSize={estimateSize}
              getScrollElement={() => scrollParent(root.current)}
              scrollTo={scrollTo}
              row={(i) => render(flat[i]!, i)}
              measure={
                narrow || density === "comfortable" || (!columned && flat.some((f) => f.kind === "row" && (f.item.column !== undefined || !!f.item.badges)))
              }
              sizes={`${narrow} ${columned}`}
            />
          ) : virtual ? (
            <FirstRows count={flat.length} estimateSize={estimateSize} row={(i) => render(flat[i]!, i)} />
          ) : (
            flat.map(render)
          )}
          {selectable && selecting && selectionBar && (
            <SelectionBar ref={bar} count={selected.size} onClear={() => setSelected(new Set())}>
              {selectionActions}
            </SelectionBar>
          )}
        </div>
        <MoreRows
          ids={rowKeys}
          hasMore={hasMore}
          loading={loadingMore}
          onLoadMore={onLoadMore}
          onLand={(i) => focusLine(flat.findIndex((f) => f.key === rowKeys[i]))}
        />
      </Headed.Provider>
    </InsetContent>
  );
});
List.displayName = "List";

const Headed = createContext(false);

// As wide as the widest row's actions, in every row and under no heading of its own.
const ACTIONS_COLUMN = { minWidth: "var(--k-list-actions, 0px)" };
// Under a finger they always show, so they close the row, as they do on a phone; a control at its end stays the last.
const actionsPlace = (ended: boolean) => !ended && "coarse:order-last";
const DATE_COLUMN = { minWidth: "max(112px, var(--k-list-date, 0px))" };
const END_COLUMN = { minWidth: "max(96px, var(--k-list-end, 0px))" };

interface HeadingsProps {
  headings: ListHeadings;
  dated: boolean;
  acted: boolean;
  ended: boolean;
  columnWidth: number | undefined;
  selectable: boolean;
}

// The line under it is a table's: strong, and on a phone as wide as the rows' own.
const headLine = (card: boolean) => cn("flex h-36 items-center gap-12 rule-b", card ? "px-20" : "px-12 max-sm:mx-16 max-sm:px-0");

function Headings({ headings, dated, acted, ended, columnWidth, selectable }: HeadingsProps) {
  const card = useInset();
  const padded = useGutterPadded();
  return (
    <div role="row" aria-rowindex={1} className={card ? "px-0" : pageRow(padded)}>
      <div className={cn("text-caption font-medium text-fg-secondary", headLine(card))}>
        {selectable && <span aria-hidden className="size-18 shrink-0" />}
        <span role="columnheader" className="min-w-0 flex-1 truncate">
          {headings.title}
        </span>
        {headings.meta && (
          <span role="columnheader" className="flex shrink-0 items-center gap-6">
            {headings.meta}
          </span>
        )}
        {columnWidth !== undefined && headings.column && (
          <span role="columnheader" className="shrink-0 truncate" style={{ width: columnWidth }}>
            {headings.column}
          </span>
        )}
        {acted && <span aria-hidden className={cn("-ml-4 shrink-0", actionsPlace(ended))} style={ACTIONS_COLUMN} />}
        {dated && (
          <span role="columnheader" className="shrink-0 text-right whitespace-nowrap" style={DATE_COLUMN}>
            {headings.date}
          </span>
        )}
        {ended && (
          <span role="columnheader" className="shrink-0 text-right whitespace-nowrap" style={END_COLUMN}>
            {headings.end}
          </span>
        )}
      </div>
    </div>
  );
}

function clearOfBar(el: HTMLElement, bar: HTMLElement | null) {
  const top = bar?.firstElementChild?.getBoundingClientRect().top;
  if (top === undefined) return;
  const covered = el.getBoundingClientRect().bottom + 8 - top;
  if (covered > 0) scrollParent(el)?.scrollBy({ top: covered });
}

function FirstRows({ count, estimateSize, row }: { count: number; estimateSize: (index: number) => number; row: (index: number) => ReactNode }) {
  const hydrating = useHydrating();
  const view = hydrating ? 1024 : window.innerHeight;
  const rows: ReactNode[] = [];
  let total = 0;
  let extra = 12;
  for (let i = 0; i < count; i++) {
    if (total >= view && extra-- <= 0) {
      for (let j = i; j < count; j++) total += estimateSize(j);
      break;
    }
    rows.push(
      <div key={i} role="presentation" className="absolute top-0 left-0 w-full" style={{ transform: `translateY(${Math.round(total)}px)` }}>
        {row(i)}
      </div>,
    );
    total += estimateSize(i);
  }
  return (
    <div role="presentation" className="relative w-full" style={{ height: total }}>
      {rows}
    </div>
  );
}

// The headings' words come with the rows, whose dates and actions decide how wide the columns are; until then bars hold their line.
function LoadingRows({ shape, headed, grouped }: { shape: RowShape; headed: boolean; grouped: boolean }) {
  const padded = useGutterPadded();
  return (
    <div role="presentation">
      {headed && (
        <div className={shape.card ? undefined : pageRow(padded)}>
          <div className={cn("justify-between", headLine(shape.card))}>
            <Bar w={48} />
            <Bar w={64} />
          </div>
        </div>
      )}
      {grouped && (
        <div className={shape.card ? "bg-fill-1" : pageRow(padded)}>
          <div
            className={cn(
              "flex items-center gap-12",
              shape.marks ? cn("row-rule", shape.narrow ? "h-64 ps-40" : "h-56 ps-36") : "h-36",
              shape.card ? "px-20" : !shape.marks && "px-12 max-sm:px-16",
            )}
          >
            {shape.marks && <Skeleton className="size-24 shrink-0 rounded-avatar" />}
            <Bar w={96} />
          </div>
        </div>
      )}
      {shapedRows(shape, 6, padded)}
    </div>
  );
}

interface RowShape extends ListGhost {
  density: keyof typeof KAESO_LIST_VARIANTS.density;
  card: boolean;
  narrow: boolean;
  /** The second line stands under the title instead of beside it. */
  two: boolean;
}

const TITLES = [136, 176, 112, 160];
const LINES = [184, 128, 216, 152];

function Bar({ w, ghost, faint }: { w: number; ghost?: boolean | undefined; faint?: boolean | undefined }) {
  if (!ghost) return <Skeleton shape="line" style={{ width: w }} />;
  return <span className={cn("h-8 rounded-bar", faint ? "bg-fill-1" : "bg-fill-2")} style={{ width: w }} />;
}

// Bars in the places of a row's text, each row with its rule: still ones behind an empty list's message, moving ones while
// it loads. They give way where the row is too short for them, so the page never scrolls sideways.
function shapedRows({ density, card, narrow, two, ...shape }: RowShape, count: number, padded: boolean, ghost = false) {
  const roomy = density === "comfortable";
  const subtitle = shape.subtitle !== false;
  const block = (key: number | string, size: string) =>
    ghost ? <span key={key} className={cn("shrink-0 bg-fill-1", size)} /> : <Skeleton key={key} className={cn("shrink-0", size)} />;
  return Array.from({ length: count }, (_, i) => {
    const line = LINES[i % LINES.length]!;
    return (
      <div key={i} aria-hidden className={card ? cn(i > 0 && "hairline-t") : pageRow(padded)} {...(ghost ? { style: { opacity: ghostOpacity(i) } } : {})}>
        <div
          className={cn(
            "flex items-center gap-12",
            card ? "px-20" : "px-12 row-rule max-sm:px-16",
            !roomy && two && subtitle ? "h-56" : card && density === "default" ? "h-48" : KAESO_LIST_VARIANTS.density[density].classes,
          )}
        >
          {shape.marks && !narrow && <span className="w-48 shrink-0" />}
          {shape.leading && block("leading", roomy ? "size-32 rounded-avatar" : "size-20 rounded-avatar")}
          <span className={cn("flex min-w-0", two ? "flex-col gap-8" : "items-center gap-12")}>
            <Bar ghost={ghost} w={TITLES[i % TITLES.length]! * (narrow ? 0.75 : 1)} />
            {subtitle && <Bar ghost={ghost} faint w={narrow ? line * 0.6 : line} />}
          </span>
          <span className="flex-1" />
          {!narrow && Array.from({ length: shape.meta ?? 0 }, (_, m) => block(m, "h-20 w-48 rounded-code"))}
          {shape.date !== false && (
            <span className="flex shrink-0 justify-end" style={{ minWidth: narrow ? 0 : "max(112px, var(--k-list-date, 0px))" }}>
              <Bar ghost={ghost} w={56 + (i % 3) * 8} />
            </span>
          )}
          {shape.end && (
            <span className="flex shrink-0 justify-end" style={narrow ? undefined : END_COLUMN}>
              {block("end", "h-16 w-28 rounded-pill")}
            </span>
          )}
        </div>
      </div>
    );
  });
}

export interface ListRowProps {
  item: ListItemData;
  index?: number | undefined;
  depth?: 0 | 1 | undefined;
  lastChild?: boolean | undefined;
  idWidth?: keyof typeof ID_W | undefined;
  density?: keyof typeof KAESO_LIST_VARIANTS.density | undefined;
  wrapSubtitle?: boolean | undefined;
  keepSubtitle?: boolean | undefined;
  narrow?: boolean | undefined;
  phone?: boolean | undefined;
  dated?: boolean | undefined;
  /** Whether a row of the list has actions, so that every row keeps their column. */
  acted?: boolean | undefined;
  /** Whether a row or a group of the list has a control at its end, so that every row keeps the column. */
  ended?: boolean | undefined;
  /** The width of the column for `item.column`; without one it stands under the title. */
  columnWidth?: number | undefined;
  /** The groups' heads carry a mark: the row's text starts under their titles. */
  underMark?: boolean | undefined;
  active?: boolean | undefined;
  selected?: boolean | undefined;
  /** Its detail is open beside the list. */
  current?: boolean | undefined;
  selectable?: boolean | undefined;
  /** The box takes the place of the row's picture: `over` it while it is wanted, or `instead` of it. */
  selectOnLeading?: "over" | "instead" | undefined;
  fillSelected?: boolean | undefined;
  wrapTitle?: boolean | undefined;
  selecting?: boolean | undefined;
  onSelect?: (() => void) | undefined;
  onOpen?: (() => void) | undefined;
  onFocus?: (() => void) | undefined;
  "data-force"?: string | undefined;
}

export const ListRow = forwardRef<HTMLDivElement, ListRowProps>(function ListRow(
  {
    item,
    index,
    depth = 0,
    lastChild,
    idWidth,
    density = "default",
    wrapSubtitle = false,
    keepSubtitle = false,
    narrow = false,
    phone = false,
    dated = false,
    acted = false,
    ended = false,
    columnWidth,
    underMark = false,
    active,
    selected,
    current,
    selectable,
    selectOnLeading,
    fillSelected = true,
    wrapTitle = false,
    selecting,
    onSelect,
    onOpen,
    onFocus,
    "data-force": force,
  },
  ref,
) {
  const card = useInset();
  const padded = useGutterPadded();
  const t = useUiText();
  const headed = useContext(Headed);
  // Two lines on both sides: on a phone every list's, beyond it only a comfortable one's.
  const paired = narrow && !wrapSubtitle && (phone || density === "comfortable");
  const roomy = paired || (density === "comfortable" && !(narrow && wrapSubtitle));
  const lines = narrow && !roomy && !!(item.meta || item.date);
  // A row whose value is missing stays as high as the others, whose value stands under the title.
  const off = !!item.disabled;
  const crowded = columnWidth === undefined;
  const under = item.column !== undefined && crowded;
  const line = item.subtitle ?? (under ? item.column || undefined : undefined);
  const second =
    item.badges && crowded ? (
      <span className="flex min-w-0 items-center gap-8">
        {line && <span className="min-w-0 truncate">{line}</span>}
        {/* A badge is higher than the line it stands on; the row isn't. */}
        <span className={cn("flex shrink-0 items-center gap-8", line && "-my-2")}>{item.badges}</span>
      </span>
    ) : (
      line
    );
  const stacked = (card || narrow || roomy || under || (crowded && !!item.badges)) && !!second;
  const title =
    typeof item.title === "string" ? (
      <Text truncate weight="medium" tone={off ? "inherit" : "default"} className={cn("min-w-0 shrink", stacked && "max-w-full")}>
        {item.title}
      </Text>
    ) : (
      <span className={cn("min-w-0 font-medium", wrapTitle ? "line-clamp-2" : "truncate", off ? "text-inherit" : "text-fg", stacked && "max-w-full")}>
        {item.title}
      </span>
    );
  const wraps = stacked && wrapSubtitle;
  const noted = !!item.note && !stacked && !lines;
  const picks = !!selecting && !!selectable;
  const opens = picks || !!onOpen;
  const leading = selectable && selectOnLeading === "instead" ? undefined : item.leading;
  const over = selectable && selectOnLeading === "over" && !!leading;
  const boxed = !!(selecting || selected);
  const box = selectable && (
    <span
      className={cn(
        "flex shrink-0 transition-control select-none",
        boxed ? "opacity-100" : "opacity-0 group-hover/row:opacity-100 group-focus-visible/row:opacity-100 coarse:opacity-100",
        over && "absolute inset-0 items-center justify-center",
      )}
      onClick={(e) => e.stopPropagation()}
    >
      <RowCheckbox
        checked={!!selected}
        onToggle={() => onSelect?.()}
        aria-label={t("list.selectItem", "Select {name}", { name: item.textValue ?? (typeof item.title === "string" ? item.title : item.id) })}
      />
    </span>
  );
  const trailing = item.avatar && <span className={cn("flex shrink-0", off && "opacity-50")}>{item.avatar}</span>;
  return (
    <div
      role="row"
      aria-rowindex={index !== undefined ? index + (headed ? 2 : 1) : undefined}
      className={card ? cn("px-0", index !== undefined && index > 0 && "hairline-t") : pageRow(padded)}
    >
      <div
        ref={ref}
        role="gridcell"
        aria-selected={selectable ? !!selected : undefined}
        aria-disabled={off || undefined}
        aria-current={current || undefined}
        data-active={current || undefined}
        data-index={index}
        data-row=""
        data-line-end=""
        tabIndex={active === false ? -1 : 0}
        onFocus={onFocus}
        onClick={(e: MouseEvent<HTMLElement>) => {
          if (!e.currentTarget.contains(e.target as Node) || (e.target as HTMLElement).closest("button, a, [role=checkbox]")) return;
          if (selectsText(e.currentTarget)) return;
          if (picks) onSelect?.();
          else onOpen?.();
        }}
        {...(force ? { "data-force": force } : {})}
        className={cn(
          "group/row relative flex items-center gap-12 text-body transition-control focus-ring-inset",
          opens && "cursor-pointer",
          card ? "px-20" : "px-12 row-rule max-sm:px-16",
          paired && density !== "comfortable"
            ? "min-h-56 py-8"
            : density === "comfortable"
              ? KAESO_LIST_VARIANTS.density.comfortable.classes
              : stacked || lines || wraps || under
                ? "min-h-56 py-8"
                : card && density === "default"
                  ? "h-48"
                  : KAESO_LIST_VARIANTS.density[density].classes,
          rowTone(card, !!((selected && fillSelected) || current), opens),
          "forced-colors:data-active:outline-2 forced-colors:data-active:-outline-offset-2 forced-colors:data-active:outline-solid",
          off && "pointer-events-none text-fg-disabled",
        )}
      >
        {!over && box}
        {underMark && <span aria-hidden className="w-48 shrink-0" />}
        {depth === 1 && (
          <span aria-hidden className="relative -ml-4 h-full w-16 shrink-0 self-stretch">
            <span className={cn("absolute left-6 w-1 bg-line-strong forced-line", lastChild ? "top-0 h-1/2" : "inset-y-0")} />
            <span className="absolute top-1/2 left-6 h-1 w-10 bg-line-strong forced-line" />
          </span>
        )}
        {item.glyph && (
          <span className={cn("flex size-16 shrink-0 items-center justify-center", (stacked || lines) && !roomy && "mt-2 self-start", off && "opacity-50")}>
            {item.glyph}
          </span>
        )}
        {leading && (
          <span className={cn("flex shrink-0", over && "relative", !roomy && "-mr-4", (stacked || lines) && !roomy && "self-start", off && "opacity-50")}>
            {over ? (
              <span className={cn("flex transition-control", boxed ? "opacity-0" : "group-hover/row:opacity-0 group-focus-visible/row:opacity-0")}>
                {leading}
              </span>
            ) : (
              leading
            )}
            {over && box}
          </span>
        )}
        {item.displayId && (
          <TruncatedText
            className={cn(
              "shrink-0 mono text-small tabular",
              off ? "text-fg-disabled" : selected ? "text-fg-secondary" : "text-fg-tertiary",
              idWidth && ID_W[idWidth],
            )}
          >
            {item.displayId}
          </TruncatedText>
        )}
        <span className={cn("flex min-w-0 flex-1", lines ? "flex-col items-stretch gap-4" : "contents")}>
          <span
            className={cn(
              lines ? cn("grid min-w-0 items-start gap-y-2", item.actions || trailing ? "grid-cols-row-actions gap-x-8" : "grid-cols-1") : "contents",
            )}
          >
            <span className={noted ? "flex min-w-0 flex-1 flex-col" : "contents"}>
              <span
                className={cn(
                  lines && stacked
                    ? "contents"
                    : cn("flex min-w-0", !noted && "flex-1", !lines && "row-gives:min-w-1/3", stacked ? "flex-col items-start gap-2" : "items-baseline gap-8"),
                )}
              >
                {item.badges && !crowded ? (
                  <span className="flex min-w-0 max-w-full items-center gap-12">
                    {title}
                    <span className={cn("flex shrink-0 items-center gap-8", off && "opacity-50")}>{item.badges}</span>
                  </span>
                ) : (
                  title
                )}
                {second &&
                  (stacked && item.badges && crowded ? (
                    <span className={cn("flex min-w-0 max-w-full text-small", off ? "text-fg-disabled" : "text-fg-secondary")}>{second}</span>
                  ) : stacked ? (
                    <TruncatedText
                      wrap={wraps}
                      className={cn(
                        "min-w-0 max-w-full text-small",
                        off ? "text-fg-disabled" : "text-fg-secondary",
                        lines && (item.actions || trailing) && "col-span-2",
                      )}
                    >
                      {second}
                    </TruncatedText>
                  ) : keepSubtitle ? (
                    <span className={cn("min-w-min flex-1 basis-0 text-small whitespace-nowrap", off ? "text-fg-disabled" : "text-fg-secondary")}>
                      {item.subtitle}
                    </span>
                  ) : (
                    // Beside the title it takes the room the meta and the date leave; once that is too little to read (a lone
                    // "P", "To"), it steps aside, as a table drops a column, instead of showing a sliver.
                    <span className="subtitle-room min-w-0 flex-1 basis-0">
                      <TruncatedText className={cn("block subtitle-sliver:invisible", off ? "text-fg-disabled" : "text-fg-secondary")}>
                        {item.subtitle}
                      </TruncatedText>
                    </span>
                  ))}
              </span>
              {noted && <TruncatedText className={cn("text-caption font-regular", off ? "text-fg-disabled" : "text-fg-secondary")}>{item.note}</TruncatedText>}
            </span>
            {lines && (item.actions || trailing) && (
              <span className="col-start-2 row-start-1 flex h-24 shrink-0 items-center gap-2">
                {item.actions}
                {trailing}
              </span>
            )}
          </span>
          {lines && (
            <span className="flex min-h-24 min-w-0 flex-wrap items-center gap-x-8">
              {item.meta && <span className={cn("flex min-w-0 max-w-full items-center gap-6 overflow-hidden", off && "opacity-50")}>{item.meta}</span>}
              {item.date && (
                <span className={cn("shrink-0 text-small whitespace-nowrap", figures(item.date), off ? "text-fg-disabled" : "text-fg-secondary")}>
                  {item.date}
                </span>
              )}
            </span>
          )}
        </span>
        {paired && (item.meta || item.date) && (
          <span className={cn("flex max-w-1/2 shrink-0 flex-col items-end gap-4", off && "opacity-50")}>
            {item.meta && <span className="row-end-pieces flex max-w-full min-w-0 flex-wrap items-center justify-end gap-4">{item.meta}</span>}
            {item.date && <span className={cn("max-w-full truncate text-small text-fg-secondary", figures(item.date))}>{item.date}</span>}
          </span>
        )}
        {paired && item.actions && <span className="flex shrink-0 items-center gap-2">{item.actions}</span>}
        {!lines && !paired && item.meta && (
          <span className={cn("flex shrink-0 items-center gap-6 row-gives:min-w-0 row-gives:shrink", off && "opacity-50")}>{item.meta}</span>
        )}
        {columnWidth !== undefined && item.column !== undefined && (
          <span className={cn("flex min-w-0 shrink-0", off && "opacity-50")} style={{ width: columnWidth }}>
            {/* As wide as its longest value, so nothing is measured in every row; a value that may be longer still brings its own ellipsis. */}
            <span className={cn("min-w-0 truncate text-small", off ? "text-fg-disabled" : "text-fg-secondary")}>{item.column}</span>
          </span>
        )}
        {/* Their own place beside the metadata, never over it: its badges explain themselves under the pointer. */}
        {!lines && !paired && (item.actions || acted) && (
          <span
            className={cn("flex shrink-0 justify-end", (item.meta || acted) && "-ml-4", actionsPlace(!!item.end || !!ended))}
            style={acted ? ACTIONS_COLUMN : undefined}
          >
            {item.actions && (
              <span
                data-list-actions=""
                className="flex items-center gap-2 opacity-0 transition-control group-hover/row:opacity-100 group-focus-within/row:opacity-100 row-menu-open:opacity-100 coarse:opacity-100"
              >
                {item.actions}
              </span>
            )}
          </span>
        )}
        {!lines && !paired && (item.date || dated) && (
          <span
            className={cn("shrink-0 text-right text-small whitespace-nowrap", figures(item.date), off ? "text-fg-disabled" : "text-fg-secondary")}
            style={DATE_COLUMN}
          >
            <span data-list-date="">{item.date}</span>
          </span>
        )}
        {!lines && trailing}
        {(item.end || (ended && !narrow)) && (
          <span className="flex shrink-0 justify-end" style={narrow ? undefined : END_COLUMN}>
            <span data-list-end="" className="flex shrink-0 items-center">
              {item.end}
            </span>
          </span>
        )}
      </div>
    </div>
  );
});
ListRow.displayName = "ListRow";

export interface GroupHeaderProps {
  title: ReactNode;
  glyph?: ReactNode | undefined;
  count?: number | undefined;
  collapsed?: boolean | undefined;
  onToggle?: (() => void) | undefined;
  onAdd?: (() => void) | undefined;
  addLabel?: string | undefined;
  actions?: ReactNode | undefined;
  indent?: boolean | undefined;
  first?: boolean | undefined;
  index?: number | undefined;
  active?: boolean | undefined;
  onFocus?: (() => void) | undefined;
}

export const GroupHeader = forwardRef<HTMLDivElement, GroupHeaderProps>(function GroupHeader(
  { title, glyph, count, collapsed, onToggle, onAdd, addLabel, actions, indent, first, index, active, onFocus },
  ref,
) {
  const card = useInset();
  const padded = useGutterPadded();
  const t = useUiText();
  const headed = useContext(Headed);
  return (
    <div
      ref={ref}
      role="row"
      aria-rowindex={index !== undefined ? index + (headed ? 2 : 1) : undefined}
      onFocus={onFocus}
      className={card ? cn("group/gh bg-fill-1", !first && "hairline-t") : cn("group/gh", !first && "pt-16", pageRow(padded))}
    >
      <div role="gridcell" data-line-end="" className={cn("flex h-36 items-center gap-4", card ? "pr-20 pl-8" : "pr-12 max-sm:pr-16")}>
        <button
          type="button"
          aria-expanded={!collapsed}
          data-index={index}
          tabIndex={active === false ? -1 : 0}
          onClick={onToggle}
          className={cn(
            "relative flex h-28 min-w-0 cursor-pointer items-center gap-8 rounded-pill px-12 text-small text-fg-secondary transition-control focus-ring tap-target max-sm:px-16",
            card ? "hover:bg-fill-2 active:bg-fill-3" : "hover:bg-fill-1 active:bg-fill-2",
          )}
        >
          {indent && !card && <span aria-hidden className="w-22 shrink-0" />}
          {glyph && <span className="flex size-16 items-center justify-center">{glyph}</span>}
          <TruncatedText className="text-body font-medium text-fg">{title}</TruncatedText>
          {count !== undefined && <span className="tabular">{count}</span>}
          <Icon icon={icons.chevronRight} size="xs" className={cn("collapse-turn", !collapsed && "rotate-90")} />
        </button>
        <span className="flex-1" />
        {actions && <span className="flex shrink-0 items-center gap-4">{actions}</span>}
        {onAdd && (
          <span className="flex opacity-0 transition-control group-hover/gh:opacity-100 group-focus-within/gh:opacity-100 coarse:opacity-100">
            <Button variant="ghost" icon={icons.add} aria-label={addLabel ?? t("list.add", "Add")} size="xs" onClick={onAdd} />
          </span>
        )}
      </div>
    </div>
  );
});
GroupHeader.displayName = "GroupHeader";

interface MarkedHeaderProps {
  group: ListGroup;
  collapsed: boolean;
  onToggle: () => void;
  narrow: boolean;
  /** Its state stands under its title, as the rows' second line does. */
  stacked: boolean;
  dated: boolean;
  ended: boolean;
  index: number;
  active: boolean;
  onFocus: () => void;
}

// The button lies under the whole line, so the line folds wherever it is pressed but on what has a job of its own.
function MarkedHeader({ group, collapsed, onToggle, narrow, stacked, dated, ended, index, active, onFocus }: MarkedHeaderProps) {
  const card = useInset();
  const padded = useGutterPadded();
  const headed = useContext(Headed);
  const title = useId();
  const state = group.state && <span className="pointer-events-auto flex shrink-0 items-center gap-12 text-small">{group.state}</span>;
  return (
    <div role="row" aria-rowindex={index + (headed ? 2 : 1)} onFocus={onFocus} className={card ? cn("px-0", index > 0 && "hairline-t") : pageRow(padded)}>
      <div
        role="gridcell"
        data-line-end=""
        className={cn(
          "relative flex items-center gap-12 text-body transition-control",
          narrow ? "h-64" : "h-56",
          card ? "px-20" : "px-12 row-rule max-sm:px-16",
          rowTone(card, false, true),
        )}
      >
        <button
          type="button"
          aria-expanded={!collapsed}
          aria-labelledby={title}
          data-index={index}
          tabIndex={active ? 0 : -1}
          onClick={onToggle}
          className="absolute inset-0 cursor-pointer focus-ring-inset"
        />
        <span className="pointer-events-none relative flex min-w-0 flex-1 items-center gap-12">
          <span className="flex shrink-0 items-center gap-8">
            <Icon icon={icons.chevronRight} size="sm" className={cn("collapse-turn text-fg-tertiary", !collapsed && "rotate-90")} />
            {group.leading}
          </span>
          <span className={cn("flex min-w-0", stacked ? "flex-col items-start gap-2" : "items-baseline gap-12")}>
            <span id={title} className="min-w-0 max-w-full truncate font-medium text-fg">
              {group.title}
            </span>
            {state}
          </span>
        </span>
        {dated && (
          <span
            className={cn("pointer-events-none relative shrink-0 text-right text-small whitespace-nowrap text-fg-secondary", figures(group.date))}
            style={DATE_COLUMN}
          >
            <span data-list-date="">{group.date}</span>
          </span>
        )}
        {ended && (
          <span className="pointer-events-none relative flex shrink-0 justify-end" style={narrow ? undefined : END_COLUMN}>
            <span data-list-end="" className="pointer-events-auto flex shrink-0 items-center">
              {group.end}
            </span>
          </span>
        )}
      </div>
    </div>
  );
}

export interface SelectionBarProps {
  count: number;
  onClear: () => void;
  children?: ReactNode | undefined;
}

export const SelectionBar = forwardRef<HTMLDivElement, SelectionBarProps>(function SelectionBar({ count, onClear, children }, ref) {
  const container = usePortalContainer();
  const t = useUiText();
  const hydrating = useHydrating();
  if (hydrating) return null;
  return createPortal(
    <div
      ref={ref}
      role="region"
      aria-label={t("list.selection", "Selection")}
      className="pointer-events-none fixed right-0 bottom-24 left-0 z-50 flex justify-center px-16"
    >
      <div className="pointer-events-auto flex min-h-44 items-center gap-4 rounded-pill bg-toast py-6 pr-6 pl-16 text-body font-medium text-toast-fg shadow-toast popup-motion away">
        <span className="pr-8 tabular">{t("list.selected", "{count} selected", { count: String(count) })}</span>
        <span className="mr-4 h-20 w-1 bg-toast-action" aria-hidden />
        {children}
        <button
          type="button"
          onClick={onClear}
          aria-label={t("list.clearSelection", "Clear selection")}
          className="inline-flex size-32 cursor-pointer items-center justify-center rounded-pill text-toast-fg-secondary transition-control hover:bg-toast-action hover:text-toast-fg focus-ring"
        >
          <Icon icon={icons.close} size="sm" />
        </button>
      </div>
    </div>,
    container ?? document.body,
  );
});
SelectionBar.displayName = "SelectionBar";

export interface SelectionActionProps {
  children: ReactNode;
  onClick?: (() => void) | undefined;
  icon?: IconData | undefined;
  danger?: boolean | undefined;
}

export const SelectionAction = forwardRef<HTMLButtonElement, SelectionActionProps>(function SelectionAction({ children, onClick, icon, danger }, ref) {
  return (
    <button
      ref={ref}
      type="button"
      onClick={onClick}
      className={cn(
        "inline-flex h-32 cursor-pointer items-center gap-6 rounded-pill px-12 text-body font-medium transition-control hover:bg-toast-action focus-ring",
        danger ? "text-toast-danger" : "text-toast-fg",
        icon && "pl-10",
      )}
    >
      {icon && <Icon icon={icon} size="sm" className={danger ? undefined : "text-toast-fg-secondary"} />}
      {children}
    </button>
  );
});
SelectionAction.displayName = "SelectionAction";
