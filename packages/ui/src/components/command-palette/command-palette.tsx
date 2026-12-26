import { usePortalContainer } from "../../utils/portal-context.js";
import { forwardRef, Fragment, memo, useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode, type Ref } from "react";
import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { PhoneLayerHead, usePhoneLayer } from "../../utils/phone-layer.js";
import { useRestoreFocus } from "../../utils/restore-focus.js";
import { useOpenSession, useScopedDialog } from "../../utils/dialog-scope.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon, type IconData } from "../icon/icon.js";
import { Kbd } from "../kbd/kbd.js";
import { useUiText } from "../../i18n/context.js";
import { CommandList, type CommandListGroup, type CommandListItem, type CommandListRowState } from "../command-list/command-list.js";
import type { Mark } from "./find.js";
import { marksOf, resultsOf, sectionsOf, type Results } from "./results.js";

export const KAESO_COMMAND_PALETTE_VARIANTS = {
  size: {
    md: { classes: "w-640", description: "640px, in the middle of the window, as high for one result as for many (default)" },
  },
} as const;
export const KAESO_COMMAND_PALETTE_DEFAULT_VARIANTS = { size: "md" } as const;

export interface CommandItem {
  id: string;
  label: string;
  icon?: IconData | undefined;
  leading?: ReactNode | undefined;
  hint?: string | undefined;
  shortcut?: string[] | string[][] | undefined;
  keywords?: string[] | undefined;
  description?: string | undefined;
  highlight?: readonly string[] | undefined;
  action?: string | undefined;
  onSelect?: (() => void) | undefined;
  children?: CommandGroup[] | undefined;
}

export interface CommandGroup {
  label?: string | undefined;
  items: CommandItem[];
  loading?: boolean | undefined;
}

export interface CommandPaletteProps {
  open?: boolean | undefined;
  onOpenChange?: ((open: boolean) => void) | undefined;
  groups: CommandGroup[];
  elsewhere?: CommandItem[] | undefined;
  placeholder?: string | undefined;
  emptyText?: ReactNode | undefined;
  onQueryChange?: ((query: string) => void) | undefined;
  hotkey?: boolean | undefined;
  keyHints?: boolean | undefined;
  inline?: boolean | undefined;
  defaultQuery?: string | undefined;
  query?: string | undefined;
  counts?: boolean | undefined;
  filter?: boolean | undefined;
}

const ID = /^[a-z]+_[0-9A-Za-z]+$/;

/** How many hits of one group a search shows before a row for the rest, while other groups have some, too. */
const FIRST = 5;

const escapeRegExp = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** Where the words a caller's own search matched stand in a text. */
function places(text: string, terms: readonly string[]): Mark[] {
  const words = terms.filter((w) => w.trim());
  if (!words.length) return [];
  // A Latin word is marked where a word starts with it, as a search matches it; other scripts anywhere.
  const pattern = words.map((w) => (/^[\p{Script=Latin}\p{N}]/u.test(w) ? `(?<![\\p{L}\\p{N}])${escapeRegExp(w)}` : escapeRegExp(w)));
  return [...text.matchAll(new RegExp(pattern.join("|"), "giu"))].map((m) => [m.index, m.index + m[0].length]);
}

// The letters that were typed at full strength, the rest a step back: by colour alone, or a name would move with every letter.
function Marked({ text, marks }: { text: string; marks: readonly Mark[] }) {
  if (!marks.length) return text;
  let at = 0;
  return (
    <>
      {/* Some screen readers say a name in the pieces it is drawn in: "Swi tch". */}
      <span className="sr-only">{text}</span>
      <span aria-hidden>
        {marks.map(([start, end]) => {
          const before = text.slice(at, start);
          at = end;
          return (
            <Fragment key={start}>
              {before}
              <span data-found="" className="text-fg forced-colors:text-current">
                {text.slice(start, end)}
              </span>
            </Fragment>
          );
        })}
        {text.slice(at)}
      </span>
    </>
  );
}

const foundIn = (item: CommandItem, results: Results): readonly Mark[] => (item.highlight ? places(item.label, item.highlight) : marksOf(item, results));

// An arrow key changes two rows: the others needn't be drawn again.
const Row = memo(function Row({ item, results, active }: { item: CommandItem; results: Results; active: boolean }) {
  const quiet = active ? "text-fg-secondary" : "text-fg-tertiary";
  const found = foundIn(item, results);
  const name = (
    <span className={cn("min-w-0 truncate forced-colors:text-current", found.length > 0 && "text-fg-secondary")}>
      <Marked text={item.label} marks={found} />
    </span>
  );
  // Two may have one name, so where a result belongs is never what gives way first.
  const area = item.hint && (
    <span className={cn("max-w-1/2 shrink-0 truncate forced-colors:text-current", ID.test(item.hint) ? "mono text-small" : "text-body", quiet)}>
      <span className="sr-only">, </span>
      {item.hint}
    </span>
  );
  return (
    <>
      {item.leading ?? (item.icon && <Icon icon={item.icon} size="sm" className={cn(active ? "text-fg" : "text-fg-tertiary", "forced-colors:text-current")} />)}
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="flex min-w-0 items-center gap-8">
          {name}
          {area}
        </span>
        {item.description && (
          <span className="min-w-0 truncate text-small text-fg-secondary forced-colors:text-current">
            <span className="sr-only">, </span>
            <Marked text={item.description} marks={places(item.description, item.highlight ?? [])} />
          </span>
        )}
      </span>
      {item.shortcut && (
        <span className="flex shrink-0 items-center foot:hidden">
          <span className="sr-only">, </span>
          <Kbd keys={item.shortcut} tone="plain" className={quiet} />
        </span>
      )}
      {item.children && <Icon icon={icons.chevronRight} size="xs" className={cn("-mr-4 shrink-0", quiet)} />}
    </>
  );
});

function KeyHint({ keys, children }: { keys: string; children: ReactNode }) {
  return (
    <span className="inline-flex items-baseline gap-6">
      <Kbd tone="plain" className="h-auto">
        {keys}
      </Kbd>
      {children}
    </span>
  );
}

interface Step {
  id: string;
  title: string;
  /** What was typed where it was opened, which is there again on the way back. */
  query: string;
}

/** The groups of the page a person is on, as they are now: what a page holds may still be loading when it is opened. */
function pageOf(groups: CommandGroup[], trail: readonly Step[]): CommandGroup[] {
  let page = groups;
  for (const { id } of trail) {
    const find = (all: readonly CommandGroup[]): CommandGroup[] | undefined => {
      for (const group of all)
        for (const item of group.items) {
          const found = item.children && (item.id === id ? item.children : find(item.children));
          if (found) return found;
        }
      return undefined;
    };
    page = find(page) ?? [];
  }
  return page;
}

function Palette({
  groups,
  elsewhere,
  keyHints = true,
  placeholder: placeholderProp,
  emptyText,
  onQueryChange,
  close,
  inline,
  defaultQuery = "",
  query: controlledQuery,
  counts = false,
  filter = true,
  rootRef,
}: CommandPaletteProps & { close: () => void; rootRef?: Ref<HTMLDivElement> | undefined }) {
  const t = useUiText();
  const [trail, setTrail] = useState<Step[]>([]);
  const [left, setLeft] = useState<string>();
  const page = trail.at(-1);
  const placeholder =
    placeholderProp && !page ? placeholderProp : page ? t("commandList.search", "Search") : t("commandPalette.placeholder", "Search or run a command");
  const [ownQuery, setOwnQuery] = useState(defaultQuery);
  const query = controlledQuery ?? ownQuery;
  const typed = query.trim();
  const setQuery = (next: string) => {
    setOwnQuery(next);
    onQueryChange?.(next);
  };
  const input = useRef<HTMLInputElement>(null);
  const source = useMemo(() => pageOf(groups, trail), [groups, trail]);
  const deep = filter && typed !== "";
  const sections = useMemo(() => sectionsOf(source, deep), [source, deep]);
  const loading = sections.some((s) => s.loading);
  // `rows` is how many of each group stand there for this search: none of them goes when another group arrives.
  const [held] = useState<{ page?: string | undefined; results?: Results | undefined; rows: Map<string, number> }>({ rows: new Map() });
  const at = page?.id;
  const results = useMemo(() => {
    const next = resultsOf(sections, filter ? typed : "", held.page === at ? held.results : undefined);
    if (held.page !== at || held.results?.query !== next.query) held.rows = new Map();
    held.page = at;
    held.results = next;
    return next;
  }, [sections, filter, typed, at, held]);
  const [grown, setGrown] = useState<{ query: string; ids: readonly string[] }>({ query: "", ids: [] });

  const { listGroups, byId, rests, found } = useMemo(() => {
    const byId = new Map<string, CommandItem>();
    const rests = new Map<string, string>();
    const row = (item: CommandItem, section: string): CommandListItem => {
      const known = byId.get(item.id);
      // Two pages may each have an item of one id, and a search shows both.
      const value = known && known !== item ? `${item.id}~${section}` : item.id;
      byId.set(value, item);
      return {
        value,
        label: item.label,
        ...(item.description ? { lines: 2 as const } : {}),
        render: ({ active }: CommandListRowState) => <Row item={item} results={results} active={active} />,
      };
    };
    const several = results.sections.filter((s) => s.items.length).length > 1;
    const listGroups = results.sections.map((s): CommandListGroup => {
      const first = Math.max(FIRST, held.rows.get(s.id) ?? 0);
      const cut = (several || loading) && results.query !== "" && s.items.length > first + 1 && !(grown.query === typed && grown.ids.includes(s.id));
      const items = (cut ? s.items.slice(0, first) : s.items).map((item) => row(item, s.id));
      const rest = s.items.length - first;
      held.rows.set(s.id, items.length);
      if (cut) {
        rests.set(`~more~${s.id}`, s.id);
        items.push({
          value: `~more~${s.id}`,
          label: t("commandPalette.more", "{count} more", { count: rest }),
          yields: true,
          render: ({ active }) => (
            <>
              <Icon icon={icons.chevronDown} size="sm" className={cn(active ? "text-fg" : "text-fg-tertiary", "forced-colors:text-current")} />
              <span className="text-fg-secondary forced-colors:text-current">{t("commandPalette.more", "{count} more", { count: rest })}</span>
            </>
          ),
        });
      }
      return {
        id: s.id,
        // The page's name stands in the field: over its only group a caption would say it twice.
        ...(s.label && !(page && results.sections.length === 1) ? { label: s.label } : {}),
        ...(s.loading ? { loading: true } : {}),
        found: s.items.length,
        items,
      };
    });
    const found = results.sections.reduce((n, s) => n + s.items.length, 0);
    if (typed && !loading && !page && elsewhere?.length) {
      const nothing = typeof emptyText === "string" ? emptyText : t("commandList.noResultsFor", "No results for “{query}”", { query: typed });
      listGroups.push({ id: "elsewhere", ...(found ? {} : { label: nothing }), items: elsewhere.map((item) => row(item, "elsewhere")) });
    }
    return { listGroups, byId, rests, found };
  }, [results, grown, typed, page, elsewhere, loading, emptyText, held, t]);

  const back = () => {
    if (!page) return;
    setTrail(trail.slice(0, -1));
    setLeft(page.id);
    setQuery(page.query);
    input.current?.focus();
  };
  const select = (id: string) => {
    const rest = rests.get(id);
    if (rest !== undefined) return setGrown((g) => ({ query: typed, ids: [...(g.query === typed ? g.ids : []), rest] }));
    const item = byId.get(id);
    if (!item) return;
    if (item.children) {
      setTrail([...trail, { id: item.id, title: item.label, query }]);
      setLeft(undefined);
      setQuery("");
      input.current?.focus();
      return;
    }
    item.onSelect?.();
    close();
  };

  return (
    <div
      ref={rootRef}
      className={cn(
        "relative flex min-h-0 flex-col overflow-hidden",
        inline ? "w-640 max-w-full palette-room rounded-dialog layer-tone bg-raised shadow-dialog" : "flex-1",
      )}
    >
      <CommandList
        ref={input}
        groups={listGroups}
        aria-label={t("commandPalette.results", "Results")}
        size="lg"
        height="fill"
        className="palette-tone"
        match={everything}
        counts={counts}
        found={found}
        inputProps={{ "data-palette-input": "" }}
        autoFocus
        query={query}
        onQueryChange={(next) => {
          setLeft(undefined);
          setQuery(next);
        }}
        page={page?.id}
        startAt={left}
        escapeClears={trail.length > 0}
        onSelect={select}
        loading={loading}
        placeholder={placeholder}
        emptyText={emptyText}
        searchLead={
          page && (
            <button
              type="button"
              aria-label={t("commandPalette.backFrom", "{page}, go back", { page: page.title })}
              onClick={back}
              className="relative inline-flex max-w-1/2 shrink-0 cursor-pointer items-center gap-10 rounded-textarea text-body-lg font-regular text-fg transition-control tap-target focus-ring"
            >
              <Icon icon={icons.chevronLeft} size="sm" className="text-fg-secondary" />
              <span className="min-w-0 truncate">{page.title}</span>
              <span aria-hidden className="text-fg-tertiary">
                /
              </span>
            </button>
          )
        }
        onInputKeyDown={(e: KeyboardEvent<HTMLInputElement>) => {
          // A key held down to empty the field stops there.
          if (((e.key === "Backspace" && !e.repeat) || e.key === "Escape") && !query && page) {
            e.preventDefault();
            e.stopPropagation();
            back();
          }
        }}
        footer={
          keyHints &&
          ((active) => {
            const item = active && byId.get(active.value);
            const does = !active ? undefined : (item?.action ?? (!item || item.children ? t("commandPalette.show", "Show") : t("commandPalette.open", "Open")));
            return (
              <div aria-hidden className="flex h-36 shrink-0 items-center gap-16 px-18 text-caption text-fg-tertiary hairline-t-strong coarse:hidden">
                {does && (
                  <span className="mr-auto text-fg-secondary">
                    <KeyHint keys="enter">{does}</KeyHint>
                  </span>
                )}
                {page && !query ? (
                  <KeyHint keys="backspace">{t("commandPalette.back", "Back")}</KeyHint>
                ) : (
                  <KeyHint keys="esc">{page ? t("commandPalette.clear", "Clear") : t("commandPalette.close", "Close")}</KeyHint>
                )}
              </div>
            );
          })
        }
      />
    </div>
  );
}

const everything = () => 1;

const OTHER_MODAL = "[role=dialog][data-open]:not([data-side]), [role=alertdialog][data-open]";

export const CommandPalette = forwardRef<HTMLDivElement, CommandPaletteProps>(function CommandPalette(props, ref) {
  const { open, onOpenChange, hotkey = true, inline } = props;
  const [inner, setInner] = useState(false);
  const isOpen = open ?? inner;
  const setOpen = (o: boolean) => {
    if (open === undefined) setInner(o);
    onOpenChange?.(o);
  };
  const toggle = useRef(() => setOpen(!isOpen));
  toggle.current = () => setOpen(!isOpen);
  const openRef = useRef(isOpen);
  openRef.current = isOpen;
  useEffect(() => {
    if (!hotkey || inline) return;
    const onKey = (e: globalThis.KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        if (!openRef.current && document.querySelector(OTHER_MODAL)) return;
        e.preventDefault();
        toggle.current();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [hotkey, inline]);
  const focus = useRestoreFocus(isOpen);
  const t = useUiText();
  const container = usePortalContainer();
  const settled = useScopedDialog(inline ? false : isOpen);
  const session = useOpenSession(isOpen);
  const layer = usePhoneLayer<HTMLDivElement>();
  const refs = useMemo(() => mergeRefs(layer.ref, ref), [layer.ref, ref]);
  if (inline) return <Palette {...props} close={() => undefined} rootRef={ref} />;
  // No motion on purpose: the palette opens many times a day, mostly from ⌘K, and any animation only delays it; the dim behind it may take its time after a press.
  return (
    <BaseDialog.Root open={isOpen} onOpenChange={(o: boolean) => setOpen(o)} onOpenChangeComplete={settled}>
      <BaseDialog.Portal container={container}>
        <BaseDialog.Backdrop data-backdrop="" className="fixed inset-0 z-50 bg-overlay backdrop-motion away" />
        <BaseDialog.Viewport className="fixed inset-0 z-50 flex items-center justify-center px-16">
          <BaseDialog.Popup
            ref={refs}
            data-phone-layer=""
            aria-label={t("commandPalette.label", "Command palette")}
            initialFocus={focus.initialFocus}
            finalFocus={focus.finalFocus}
            className="flex w-640 max-w-full palette-room flex-col overflow-hidden rounded-dialog layer-tone bg-raised text-fg shadow-dialog outline-none foot:phone-picker foot:phone-plate"
          >
            {layer.phone && <PhoneLayerHead />}
            <Palette key={session} {...props} close={() => setOpen(false)} />
          </BaseDialog.Popup>
        </BaseDialog.Viewport>
      </BaseDialog.Portal>
    </BaseDialog.Root>
  );
});
CommandPalette.displayName = "CommandPalette";
