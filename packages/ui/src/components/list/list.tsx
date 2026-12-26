import {
  createContext,
  forwardRef,
  useCallback,
  useContext,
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
import { ghostAround, ghostOpacity } from "../empty/ghost.js";
import { scrollParent } from "../../hooks/scroll-parent.js";
import { useLayoutWidth } from "../../hooks/use-layout-width.js";
import { useCoarsePointer } from "../../hooks/use-coarse-pointer.js";
import { createPortal } from "react-dom";
import { usePortalContainer } from "../../utils/portal-context.js";
import { lazyModule, useLazyModuleRetried } from "../../utils/lazy-module.js";
import { selectsText } from "../../utils/selects-text.js";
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
  children?: ListItemData[] | undefined;
  disabled?: boolean | undefined;
}

export interface ListGroup {
  id: string;
  title: ReactNode;
  glyph?: ReactNode | undefined;
  count?: number | undefined;
  items: ListItemData[];
  onAdd?: (() => void) | undefined;
  addLabel?: string | undefined;
  actions?: ReactNode | undefined;
  defaultCollapsed?: boolean | undefined;
}

type Flat = { kind: "header"; group: ListGroup; key: string } | { kind: "row"; item: ListItemData; depth: 0 | 1; lastChild: boolean; key: string };

/** The shape of the faint rows an empty list draws behind its message, like its real rows. */
export interface ListGhost {
  /** A second line of text beside the title, as most rows have (default). */
  subtitle?: boolean | undefined;
  /** How many badges a row carries before its date. */
  meta?: number | undefined;
  /** A date at the row's end (default). */
  date?: boolean | undefined;
  /** A picture or mark before the title. */
  leading?: boolean | undefined;
}

export interface ListHeadings {
  title?: ReactNode | undefined;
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
  selectable?: boolean | undefined;
  selectOnLeading?: boolean | undefined;
  selected?: Set<string> | undefined;
  onSelectedChange?: ((selected: Set<string>) => void) | undefined;
  idWidth?: 48 | 64 | 80 | 96 | 120 | undefined;
  density?: keyof typeof KAESO_LIST_VARIANTS.density | undefined;
  wrapSubtitle?: boolean | undefined;
  keepSubtitle?: boolean | undefined;
  stackOnPhone?: boolean | undefined;
  inset?: boolean | undefined;
  virtualizeAbove?: number | undefined;
  selectionActions?: ReactNode | undefined;
  selectionBar?: boolean | undefined;
  loading?: boolean | undefined;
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
    selectable,
    selectOnLeading,
    selected: selectedProp,
    onSelectedChange,
    idWidth,
    density = "default",
    wrapSubtitle = false,
    keepSubtitle = false,
    stackOnPhone = false,
    inset: insetProp,
    virtualizeAbove = 100,
    selectionActions,
    selectionBar = true,
    loading,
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
  const [collapsed, setCollapsed] = useState<Set<string>>(() => new Set((groups ?? []).filter((g) => g.defaultCollapsed).map((g) => g.id)));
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

  const flat = useMemo<Flat[]>(() => {
    const rows = (list: ListItemData[]): Flat[] =>
      list.flatMap((item) => [
        { kind: "row" as const, item, depth: 0 as const, lastChild: false, key: item.id },
        ...(item.children ?? []).map((c, i, a) => ({ kind: "row" as const, item: c, depth: 1 as const, lastChild: i === a.length - 1, key: c.id })),
      ]);
    if (groups) return groups.flatMap((g) => [{ kind: "header" as const, group: g, key: `h-${g.id}` }, ...(collapsed.has(g.id) ? [] : rows(g.items))]);
    return rows(items ?? []);
  }, [items, groups, collapsed]);
  const firstRow = flat.findIndex((f) => f.kind === "row");
  const dated = flat.some((f) => f.kind === "row" && f.item.date !== undefined);
  const acted = !narrow && flat.some((f) => f.kind === "row" && !!f.item.actions);
  const none = groups ? groups.every((g) => g.items.length === 0) : (items ?? []).length === 0;
  // An empty list on a page or in a card draws faint rows behind its message; in a sheet or a dialog the message stands alone.
  const ghosted = none && !!empty && !loading && !!ghost && (inset || !padded);
  const headed = !!headings && (!narrow || (phone && !!headings.phone)) && (!none || ghosted);

  const virtual = flat.length > virtualizeAbove;
  const coarse = useCoarsePointer();
  // A finger has no hover, so there the box always stands, in a column of its own and in place of the picture.
  const boxColumn = !!selectable && !(selectOnLeading && !coarse);
  const estimateSize = (i: number) =>
    flat[i]?.kind === "header"
      ? i === 0
        ? 36
        : 52
      : phone && !wrapSubtitle && !stackOnPhone
        ? 56
        : narrow || density === "comfortable"
          ? 64
          : density === "compact" && !coarse
            ? 36
            : 44;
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
    const now = line();
    if (now) reach(now);
    else requestAnimationFrame(() => reach(line()));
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
    const columns = (["date", "actions"] as const).filter((c) => !narrow && (c === "date" ? dated : acted));
    for (const c of ["date", "actions"] as const) if (!columns.includes(c)) el.style.removeProperty(`--k-list-${c}`);
    if (!columns.length) return;
    const widest = { date: 0, actions: 0 };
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
  }, [flat, narrow, dated, acted]);
  const hadVirtualRows = useRef(!!VirtualRows);
  useLayoutEffect(() => {
    if (VirtualRows && !hadVirtualRows.current && active >= 0 && document.activeElement === document.body) {
      root.current?.querySelector<HTMLElement>(`[data-index="${active}"]`)?.focus();
    }
    hadVirtualRows.current = !!VirtualRows;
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
      if (!row.disabled) onOpen?.(row);
    } else if (e.key === "Escape" && selectable && selected.size) {
      setSelected(new Set());
    }
  };
  const selecting = selected.size > 0;
  useLayoutEffect(() => {
    const focused = document.activeElement;
    if (selecting && focused instanceof HTMLElement && root.current?.contains(focused)) clearOfBar(focused, bar.current);
  }, [selecting]);
  const render = (f: Flat, i: number) =>
    f.kind === "header" ? (
      <GroupHeader
        key={f.key}
        title={f.group.title}
        glyph={f.group.glyph}
        count={f.group.count ?? f.group.items.length}
        collapsed={collapsed.has(f.group.id)}
        onToggle={() => {
          const s = new Set(collapsed);
          if (s.has(f.group.id)) s.delete(f.group.id);
          else s.add(f.group.id);
          setCollapsed(s);
        }}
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
        active={i === tabStop}
        selected={selected.has(f.item.id)}
        selectable={!!selectable}
        selectOnLeading={selectOnLeading ? (coarse ? "instead" : "over") : undefined}
        selecting={selecting}
        onSelect={() => toggle(f.item.id)}
        onOpen={() => onOpen?.(f.item)}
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
              selectable={boxColumn}
              ruled={!groups}
            />
          )}
          {loading && (none || flat.length === 0) ? (
            <LoadingRows density={density} grouped={!!groups} />
          ) : none && empty ? (
            <div role="row">
              <div role="gridcell">
                {ghosted ? ghostAround(ghostRows(ghost, density, narrow, inset, padded), <div className={cn(!inset && "max-sm:px-16")}>{empty}</div>) : empty}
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
              measure={narrow || density === "comfortable"}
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
      </Headed.Provider>
    </InsetContent>
  );
});
List.displayName = "List";

const Headed = createContext(false);

// As wide as the widest row's actions, in every row and under no heading of its own.
const ACTIONS_COLUMN = { minWidth: "var(--k-list-actions, 0px)" };

interface HeadingsProps {
  headings: ListHeadings;
  dated: boolean;
  acted: boolean;
  selectable: boolean;
  ruled: boolean;
}

function Headings({ headings, dated, acted, selectable, ruled }: HeadingsProps) {
  const card = useInset();
  const padded = useGutterPadded();
  return (
    <div role="row" aria-rowindex={1} className={card ? "px-0" : pageRow(padded)}>
      <div className={cn("flex h-32 items-center gap-12 text-small text-fg-tertiary", card ? "px-20" : "px-12 max-sm:px-16", ruled && !card && "row-rule")}>
        {selectable && <span aria-hidden className="size-18 shrink-0" />}
        <span role="columnheader" className="min-w-0 flex-1 truncate">
          {headings.title}
        </span>
        {headings.meta && (
          <span role="columnheader" className="flex shrink-0 items-center gap-6">
            {headings.meta}
          </span>
        )}
        {acted && <span aria-hidden className="-ml-4 shrink-0" style={ACTIONS_COLUMN} />}
        {dated && (
          <span role="columnheader" className="shrink-0 text-right whitespace-nowrap" style={{ minWidth: "max(112px, var(--k-list-date, 0px))" }}>
            {headings.date}
          </span>
        )}
      </div>
    </div>
  );
}

function rowTone(card: boolean, selected: boolean) {
  if (selected)
    return card
      ? "bg-raised-pressed controls-on-fill hover:raised-selected-hover active:raised-selected-hover"
      : "bg-fill-2 controls-on-fill hover:bg-fill-3 active:bg-fill-3";
  return card ? "hover:bg-raised-hover hover:controls-on-fill active:bg-raised-pressed" : "hover:bg-fill-1 hover:controls-on-fill active:bg-fill-2";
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

function LoadingRows({ density, grouped }: { density: keyof typeof KAESO_LIST_VARIANTS.density; grouped: boolean }) {
  const padded = useGutterPadded();
  return (
    <div role="presentation">
      {grouped && (
        <div role="presentation" className={pageRow(padded)}>
          <div className="flex h-36 items-center px-12 max-sm:px-16">
            <Skeleton shape="line" className="w-80" />
          </div>
        </div>
      )}
      {[62, 48, 70, 54, 40, 58].map((w, i) => (
        <div key={i} role="presentation" className={pageRow(padded)}>
          <div className={cn("flex items-center gap-12 px-12 max-sm:px-16", KAESO_LIST_VARIANTS.density[density].classes)}>
            <Skeleton shape="line" className="min-w-0" style={{ width: `${w}%` }} />
            <span className="flex-1" />
            <Skeleton shape="line" className="w-64 shrink-0" />
          </div>
        </div>
      ))}
    </div>
  );
}

const GHOST_TITLE = [136, 176, 112, 160, 128, 184, 104, 152, 120, 168];
const GHOST_LINE = [184, 128, 216, 152, 200, 120, 168, 232, 144, 192];

function Bar({ w, faint }: { w: number; faint?: boolean | undefined }) {
  return <span className={cn("h-8 rounded-bar", faint ? "bg-fill-1" : "bg-fill-2")} style={{ width: w }} />;
}

// Still bars in the places of a row's text, as many rows as fill a page (three in a card), each with its rule. They give way
// where the row is too short for them, so the page never scrolls sideways.
function ghostRows(shape: ListGhost, density: keyof typeof KAESO_LIST_VARIANTS.density, narrow: boolean, card: boolean, padded: boolean) {
  const count = card ? 3 : 10;
  return GHOST_TITLE.slice(0, count).map((w, i) => (
    <div key={i} aria-hidden className={card ? cn(i > 0 && "hairline-t") : pageRow(padded)} style={{ opacity: ghostOpacity(i, count) }}>
      <div
        className={cn(
          "flex items-center gap-12",
          card ? cn("px-20", density === "comfortable" ? "h-64" : "h-48") : cn("px-12 row-rule max-sm:px-16", KAESO_LIST_VARIANTS.density[density].classes),
        )}
      >
        {shape.leading && <span className={cn("shrink-0 rounded-avatar bg-fill-1", density === "comfortable" ? "size-32" : "size-20")} />}
        {density === "comfortable" ? (
          <span className="flex flex-col gap-8">
            <Bar w={narrow ? w * 0.75 : w} />
            {shape.subtitle !== false && <Bar w={narrow ? GHOST_LINE[i]! * 0.6 : GHOST_LINE[i]!} faint />}
          </span>
        ) : (
          <>
            <Bar w={narrow ? w * 0.75 : w} />
            {shape.subtitle !== false && !narrow && <Bar w={GHOST_LINE[i]!} faint />}
          </>
        )}
        <span className="flex-1" />
        {!narrow && Array.from({ length: shape.meta ?? 0 }, (_, m) => <span key={m} className="h-20 w-48 shrink-0 rounded-code bg-fill-1" />)}
        {shape.date !== false && (
          <span className="flex shrink-0 justify-end" style={{ minWidth: narrow ? 0 : "max(112px, var(--k-list-date, 0px))" }}>
            <Bar w={56 + (i % 3) * 8} />
          </span>
        )}
      </div>
    </div>
  ));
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
  active?: boolean | undefined;
  selected?: boolean | undefined;
  selectable?: boolean | undefined;
  /** The box takes the place of the row's picture: `over` it while it is wanted, or `instead` of it. */
  selectOnLeading?: "over" | "instead" | undefined;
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
    active,
    selected,
    selectable,
    selectOnLeading,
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
  const stacked = (card || lines || roomy) && !!item.subtitle;
  const wraps = stacked && wrapSubtitle;
  const noted = !!item.note && !stacked && !lines;
  const off = !!item.disabled;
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
        data-index={index}
        data-row=""
        tabIndex={active === false ? -1 : 0}
        onFocus={onFocus}
        onClick={(e: MouseEvent<HTMLElement>) => {
          if (!e.currentTarget.contains(e.target as Node) || (e.target as HTMLElement).closest("button, a, [role=checkbox]")) return;
          if (selectsText(e.currentTarget)) return;
          if (selecting && selectable) onSelect?.();
          else onOpen?.();
        }}
        {...(force ? { "data-force": force } : {})}
        className={cn(
          "group/row relative flex cursor-pointer items-center gap-12 text-body transition-control focus-ring-inset",
          card ? "px-20" : "px-12 row-rule max-sm:px-16",
          paired && density !== "comfortable"
            ? "min-h-56 py-8"
            : density === "comfortable"
              ? KAESO_LIST_VARIANTS.density.comfortable.classes
              : stacked || lines || wraps
                ? "min-h-56 py-8"
                : card && density === "default"
                  ? "h-48"
                  : KAESO_LIST_VARIANTS.density[density].classes,
          rowTone(card, !!selected),
          off && "pointer-events-none text-fg-disabled",
        )}
      >
        {!over && box}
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
                {typeof item.title === "string" ? (
                  <Text truncate weight="medium" tone={off ? "inherit" : "default"} className={cn("min-w-0 shrink", stacked && "max-w-full")}>
                    {item.title}
                  </Text>
                ) : (
                  <span className={cn("min-w-0 truncate font-medium", off ? "text-inherit" : "text-fg", stacked && "max-w-full")}>{item.title}</span>
                )}
                {item.subtitle &&
                  (stacked ? (
                    <TruncatedText
                      wrap={wraps}
                      className={cn(
                        "min-w-0 max-w-full text-small",
                        off ? "text-fg-disabled" : "text-fg-secondary",
                        lines && (item.actions || trailing) && "col-span-2",
                      )}
                    >
                      {item.subtitle}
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
        {/* Their own place beside the metadata, never over it: its badges explain themselves under the pointer. */}
        {!lines && !paired && (item.actions || acted) && (
          <span className={cn("flex shrink-0 justify-end", (item.meta || acted) && "-ml-4")} style={acted ? ACTIONS_COLUMN : undefined}>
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
            style={{ minWidth: "max(112px, var(--k-list-date, 0px))" }}
          >
            <span data-list-date="">{item.date}</span>
          </span>
        )}
        {!lines && trailing}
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
      <div role="gridcell" className={cn("flex h-36 items-center gap-4", card ? "pr-12 pl-8" : "max-sm:pr-16")}>
        <button
          type="button"
          aria-expanded={!collapsed}
          data-index={index}
          tabIndex={active === false ? -1 : 0}
          onClick={onToggle}
          className={cn(
            "relative flex h-28 min-w-0 cursor-pointer items-center gap-8 rounded-pill px-12 text-small transition-control focus-ring tap-target max-sm:px-16",
            card ? "hover:bg-fill-2 active:bg-fill-3" : "hover:bg-fill-1 active:bg-fill-2",
          )}
        >
          {indent && !card && <span aria-hidden className="w-22 shrink-0" />}
          {glyph && <span className="flex size-16 items-center justify-center">{glyph}</span>}
          <span className="truncate font-medium text-fg-secondary">{title}</span>
          {count !== undefined && <span className="text-fg-tertiary tabular">{count}</span>}
          <Icon icon={icons.chevronRight} size="xs" className={cn("text-fg-tertiary transition-transform duration-180 ease-move", !collapsed && "rotate-90")} />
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
