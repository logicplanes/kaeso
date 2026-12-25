import { usePortalContainer } from "../../utils/portal-context.js";
import { forwardRef, useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode, type Ref } from "react";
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
import { useResizeMotion } from "../../utils/resize-motion.js";
import { CommandList, type CommandListGroup, type CommandListItem, type CommandListRowState } from "../command-list/command-list.js";

export const KAESO_COMMAND_PALETTE_VARIANTS = {
  size: {
    md: { classes: "w-640", description: "640px, 20vh from the top (default)" },
  },
} as const;
export const KAESO_COMMAND_PALETTE_DEFAULT_VARIANTS = { size: "md" } as const;

export interface CommandItem {
  id: string;
  label: string;
  icon?: IconData | undefined;
  hint?: string | undefined;
  shortcut?: string[] | string[][] | undefined;
  keywords?: string[] | undefined;
  description?: string | undefined;
  highlight?: readonly string[] | undefined;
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

function matches(item: CommandListItem, q: string) {
  const hay = [item.label, ...(item.keywords ?? [])].join(" ").toLowerCase();
  return q
    .toLowerCase()
    .split(/\s+/)
    .every((w) => hay.includes(w))
    ? 1
    : 0;
}

const everything = () => 1;

const escapeRegExp = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

// The words a search matched, in semibold at full strength; the rest keeps the row's own weight and colour.
function Marked({ text, terms }: { text: string; terms: readonly string[] | undefined }) {
  const words = (terms ?? []).filter((w) => w.trim());
  if (!words.length) return <>{text}</>;
  // A Latin word is marked where a word starts with it, as a search matches it; other scripts anywhere.
  const pattern = words.map((w) => (/^[\p{Script=Latin}\p{N}]/u.test(w) ? `(?<![\\p{L}\\p{N}])${escapeRegExp(w)}` : escapeRegExp(w)));
  const parts = text.split(new RegExp(`(${pattern.join("|")})`, "giu"));
  return (
    <>
      {parts.map((part, i) =>
        i % 2 ? (
          <span key={i} className="font-semibold text-fg forced-colors:text-current">
            {part}
          </span>
        ) : (
          part
        ),
      )}
    </>
  );
}

function Palette({
  groups,
  keyHints,
  placeholder: placeholderProp,
  emptyText,
  onQueryChange,
  close,
  inline,
  defaultQuery = "",
  query: controlledQuery,
  counts,
  filter = true,
  rootRef,
}: CommandPaletteProps & { close: () => void; rootRef?: Ref<HTMLDivElement> | undefined }) {
  const t = useUiText();
  const [pages, setPages] = useState<{ title: string; groups: CommandGroup[] }[]>([]);
  const placeholder = placeholderProp ?? (pages.length ? t("commandList.search", "Search") : t("commandPalette.placeholder", "Search or run a command"));
  const [ownQuery, setOwnQuery] = useState(defaultQuery);
  const query = controlledQuery ?? ownQuery;
  const setQuery = (next: string) => {
    setOwnQuery(next);
    onQueryChange?.(next);
  };
  const input = useRef<HTMLInputElement>(null);
  const [box, setBox] = useState<HTMLElement | null>(null);
  const boxRef = useCallback(
    (el: HTMLDivElement | null) => {
      setBox(inline ? null : (el?.parentElement ?? null));
      if (typeof rootRef === "function") rootRef(el);
      else if (rootRef) rootRef.current = el;
    },
    [inline, rootRef],
  );
  useResizeMotion(box);
  const page = pages[pages.length - 1];
  const source = page ? page.groups : groups;
  const loading = source.some((g) => g.loading);
  const byId = useMemo(() => new Map(source.flatMap((g) => g.items.map((i) => [i.id, i] as const))), [source]);
  const listGroups = useMemo<CommandListGroup[]>(
    () =>
      source.map((g, gi) => ({
        // Not by its label, which may count the matches: a new one would replace every row, also under a click.
        id: String(gi),
        ...(g.label ? { label: g.label } : {}),
        ...(g.loading ? { loading: true } : {}),
        items: g.items.map((item) => ({
          value: item.id,
          label: item.label,
          keywords: [item.hint ?? "", ...(item.keywords ?? [])],
          ...(item.description ? { lines: 2 as const } : {}),
          render: ({ active }: CommandListRowState) => (
            <>
              {item.icon && <Icon icon={item.icon} size="md" className={cn(active ? "text-fg" : "text-fg-secondary", "forced-colors:text-current")} />}
              {item.description ? (
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="flex min-w-0 items-center gap-12">
                    <span className="min-w-0 truncate">
                      <Marked text={item.label} terms={item.highlight} />
                    </span>
                    {item.hint && (
                      <span
                        className={cn(
                          "ml-auto max-w-1/2 shrink-0 truncate text-body font-regular forced-colors:text-current",
                          active ? "text-fg-secondary" : "text-fg-tertiary",
                        )}
                      >
                        <span className="sr-only">, </span>
                        {item.hint}
                      </span>
                    )}
                  </span>
                  <span className="min-w-0 truncate text-small font-regular text-fg-secondary forced-colors:text-current">
                    <span className="sr-only">, </span>
                    <Marked text={item.description} terms={item.highlight} />
                  </span>
                </span>
              ) : (
                <span className="min-w-0 truncate">
                  <Marked text={item.label} terms={item.highlight} />
                </span>
              )}
              {item.hint && !item.description && (
                <span
                  className={cn(
                    "max-w-1/2 shrink-0 truncate font-regular",
                    ID.test(item.hint) ? "mono text-small" : "text-body",
                    active ? "text-fg-secondary" : "text-fg-tertiary",
                    "forced-colors:text-current",
                  )}
                >
                  <span className="sr-only">, </span>
                  {item.hint}
                </span>
              )}
              <span className="ml-auto flex shrink-0 items-center gap-8">
                {item.shortcut && (
                  <span className="flex items-center foot:hidden">
                    <span className="sr-only">, </span>
                    <Kbd keys={item.shortcut} tone="plain" className="text-fg-tertiary" />
                  </span>
                )}
                {item.children && <Icon icon={icons.chevronRight} size="sm" className="text-fg-tertiary" />}
              </span>
            </>
          ),
        })),
      })),
    [source],
  );

  const back = () => {
    setPages((p) => p.slice(0, -1));
    setQuery("");
    input.current?.focus();
  };
  const select = (id: string) => {
    const item = byId.get(id);
    if (!item) return;
    const children = item.children;
    if (children) {
      setPages((p) => [...p, { title: item.label, groups: children }]);
      setQuery("");
      input.current?.focus();
      return;
    }
    item.onSelect?.();
    close();
  };

  return (
    <div
      ref={boxRef}
      className={cn(
        "@container relative flex palette-limits foot:max-h-none min-h-0 flex-col overflow-hidden",
        inline ? "w-640 rounded-palette layer-tone bg-raised shadow-dialog" : "flex-1",
      )}
    >
      <CommandList
        ref={input}
        groups={listGroups}
        aria-label={t("commandPalette.results", "Results")}
        size="lg"
        height="fill"
        match={filter ? matches : everything}
        counts={counts}
        inputProps={{ "data-palette-input": "" }}
        autoFocus
        query={query}
        onQueryChange={setQuery}
        escapeClears={pages.length > 0}
        onSelect={select}
        loading={loading}
        placeholder={placeholder}
        emptyText={emptyText}
        searchPrefix={
          page && (
            <button
              type="button"
              aria-label={t("commandPalette.backFrom", "{page}, go back", { page: page.title })}
              onClick={back}
              className="relative inline-flex h-24 max-w-1/2 shrink-0 cursor-pointer items-center gap-2 rounded-pill bg-fill-2 pr-10 pl-6 text-caption font-medium text-fg transition-control tap-target hover:bg-fill-3 focus-ring"
            >
              <Icon icon={icons.chevronLeft} size="xs" className="text-fg-secondary" />
              <span className="min-w-0 truncate">{page.title}</span>
            </button>
          )
        }
        onInputKeyDown={(e: KeyboardEvent<HTMLInputElement>) => {
          if ((e.key === "Backspace" || e.key === "Escape") && !query && pages.length) {
            e.preventDefault();
            e.stopPropagation();
            back();
          }
        }}
        footer={
          keyHints && (
            <div className="flex h-40 shrink-0 items-center gap-16 px-18 coarse:hidden text-caption font-medium text-fg-tertiary hairline-t-strong">
              <span className="inline-flex items-center gap-6">
                <Kbd tone="plain" className="text-fg-secondary">
                  up
                </Kbd>
                <Kbd tone="plain" className="text-fg-secondary">
                  down
                </Kbd>{" "}
                {t("commandPalette.toNavigate", "to navigate")}
              </span>
              <span className="inline-flex items-center gap-6">
                <Kbd tone="plain" className="text-fg-secondary">
                  enter
                </Kbd>{" "}
                {t("commandPalette.toOpen", "to open")}
              </span>
              {pages.length > 0 && (
                <span className="inline-flex items-center gap-6">
                  <Kbd tone="plain" className="text-fg-secondary">
                    backspace
                  </Kbd>{" "}
                  {t("commandPalette.toGoBack", "to go back")}
                </span>
              )}
              <span className="ml-auto inline-flex items-center gap-6">
                <Kbd tone="plain" className="text-fg-secondary">
                  esc
                </Kbd>{" "}
                {t("commandPalette.toClose", "to close")}
              </span>
            </div>
          )
        }
      />
    </div>
  );
}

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
        <BaseDialog.Viewport className="fixed inset-0 z-50 flex items-start justify-center px-16 pt-palette">
          <BaseDialog.Popup
            ref={refs}
            data-phone-layer=""
            aria-label={t("commandPalette.label", "Command palette")}
            initialFocus={focus.initialFocus}
            finalFocus={focus.finalFocus}
            className="flex w-640 max-w-full flex-col overflow-hidden rounded-palette layer-tone bg-raised text-fg shadow-dialog outline-none foot:phone-picker foot:phone-plate"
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
