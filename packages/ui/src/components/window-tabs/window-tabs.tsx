import {
  forwardRef,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { useLayoutWidth } from "../../hooks/use-layout-width.js";
import { useUiText } from "../../i18n/context.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon, type IconData } from "../icon/icon.js";
import { Spinner } from "../loader/loader.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { Menu } from "../menu/menu.js";
import { planWindowTabs, WINDOW_TAB_GAP, type WindowTabsPlan } from "./plan.js";

export const KAESO_WINDOW_TABS_VARIANTS = {
  layout: {
    row: { classes: "", description: "Every tab that fits, equally wide, the rest in the menu (default)" },
    compact: { classes: "", description: "Only the tab in front, for a narrow window; the menu holds the others" },
  },
} as const;
export const KAESO_WINDOW_TABS_DEFAULT_VARIANTS = { layout: "row" } as const;

export interface WindowTab {
  id: string;
  title: string;
  icon?: IconData | undefined;
  busy?: boolean | undefined;
}

export interface WindowTabsProps {
  tabs: WindowTab[];
  current: string;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
  onNew: () => void;
  onMove?: ((id: string, to: number) => void) | undefined;
  onCloseOthers?: ((id: string) => void) | undefined;
  onDuplicate?: ((id: string) => void) | undefined;
  onCopyLink?: ((id: string) => void) | undefined;
  layout?: keyof typeof KAESO_WINDOW_TABS_VARIANTS.layout | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const CONTROL = "window-tab-press relative flex h-28 shrink-0 items-center rounded-sidebar transition-control select-none focus-ring-inset";
const QUIET = "text-fg-secondary hover:bg-fill-2 hover:text-fg active:bg-fill-3";
const FRONT = "segment-indicator-raised shadow-segment text-fg";

interface Drag {
  id: string;
  x: number;
  slot: number;
  moved: boolean;
  pointer: number;
}

function reducedMotion() {
  return typeof window !== "undefined" && window.matchMedia?.("(prefers-reduced-motion: reduce)").matches === true;
}

/**
 * Tabs of a window's pages on its title band, every one as wide as the others: the one in front raised like a chosen
 * segment, the others quiet until the pointer is over them. + opens a tab right after the last one, the menu after it
 * lists every tab when they don't all fit, a right-click offers the tab's actions and a drag reorders the row.
 *
 * @deprecated Patch releases keep it; the next minor release removes it, with nothing in its place.
 */
export const WindowTabs = forwardRef<HTMLDivElement, WindowTabsProps>(function WindowTabs(
  {
    tabs,
    current,
    onSelect,
    onClose,
    onNew,
    onMove,
    onCloseOthers,
    onDuplicate,
    onCopyLink,
    layout = "row",
    "aria-label": ariaLabel,
    className,
    "data-force": force,
  },
  ref,
) {
  const t = useUiText();
  const own = useRef<HTMLDivElement | null>(null);
  const refs = useMemo(() => mergeRefs(own, ref), [ref]);
  const room = useLayoutWidth(own) ?? 0;
  const at = Math.max(
    0,
    tabs.findIndex((tab) => tab.id === current),
  );
  const plan: WindowTabsPlan = planWindowTabs(tabs.length, at, room, layout === "compact");
  const step = plan.width + WINDOW_TAB_GAP;
  const buttons = useRef(new Map<string, HTMLButtonElement>());
  const focusAfter = useRef<string | null>(null);

  const [entering, setEntering] = useState<ReadonlySet<string>>(() => new Set());
  const [leaving, setLeaving] = useState<{ tab: WindowTab; slot: number }[]>([]);
  const before = useRef<{ ids: string[]; shown: WindowTab[] } | null>(null);
  const shownTabs = plan.shown.map((i) => tabs[i]).filter((tab): tab is WindowTab => !!tab);

  // A tab opens from nothing to its share and a closed one shrinks away, while the others give way, over 150ms.
  useLayoutEffect(() => {
    const last = before.current;
    before.current = { ids: tabs.map((tab) => tab.id), shown: shownTabs };
    if (!last || reducedMotion()) return;
    const added = tabs.filter((tab) => !last.ids.includes(tab.id)).map((tab) => tab.id);
    const gone = last.shown.map((tab, slot) => ({ tab, slot })).filter(({ tab }) => !tabs.some((now) => now.id === tab.id));
    if (added.length) setEntering(new Set(added));
    if (gone.length) setLeaving((was) => [...was, ...gone]);
    if (!added.length && !gone.length) return;
    let second = 0;
    const first = requestAnimationFrame(() => {
      second = requestAnimationFrame(() => setEntering(new Set()));
    });
    const done = gone.length ? setTimeout(() => setLeaving((was) => was.filter((l) => !gone.some((g) => g.tab.id === l.tab.id))), 150) : undefined;
    return () => {
      cancelAnimationFrame(first);
      cancelAnimationFrame(second);
      if (done) {
        clearTimeout(done);
        setLeaving((was) => was.filter((l) => !gone.some((g) => g.tab.id === l.tab.id)));
      }
    };
    // Only the row's ids decide what opened or closed.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tabs.map((tab) => tab.id).join("|")]);

  useEffect(() => {
    const id = focusAfter.current;
    if (!id) return;
    focusAfter.current = null;
    buttons.current.get(id)?.focus();
  });

  const drag = useRef<Drag | null>(null);
  const [dragged, setDragged] = useState<{ id: string; dx: number; slot: number } | null>(null);
  const dropSlot = dragged ? Math.max(0, Math.min(shownTabs.length - 1, dragged.slot + Math.round(dragged.dx / step))) : -1;
  const suppressClick = useRef(false);

  const pointerDown = (e: ReactPointerEvent<HTMLButtonElement>, id: string, slot: number) => {
    if (e.button !== 0) return;
    if (id !== current) onSelect(id);
    drag.current = { id, x: e.clientX, slot, moved: false, pointer: e.pointerId };
  };
  const pointerMove = (e: ReactPointerEvent<HTMLButtonElement>) => {
    const d = drag.current;
    if (!d || e.pointerId !== d.pointer || !onMove || shownTabs.length < 2) return;
    const dx = e.clientX - d.x;
    if (!d.moved && Math.abs(dx) < 4) return;
    if (!d.moved) {
      d.moved = true;
      e.currentTarget.setPointerCapture(e.pointerId);
    }
    const lo = -d.slot * step;
    const hi = (shownTabs.length - 1 - d.slot) * step;
    setDragged({ id: d.id, dx: Math.max(lo, Math.min(hi, dx)), slot: d.slot });
  };
  const pointerEnd = () => {
    const d = drag.current;
    drag.current = null;
    if (!d?.moved) return;
    suppressClick.current = true;
    const to = dropSlot;
    setDragged(null);
    const target = plan.shown[to];
    if (to !== d.slot && target !== undefined) onMove?.(d.id, target);
  };

  const choose = (index: number) => {
    const tab = tabs[(index + tabs.length) % tabs.length];
    if (!tab) return;
    focusAfter.current = tab.id;
    if (tab.id !== current) onSelect(tab.id);
    else buttons.current.get(tab.id)?.focus();
  };
  const keyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    const moves: Record<string, number> = { ArrowRight: at + 1, ArrowLeft: at - 1, Home: 0, End: tabs.length - 1 };
    const next = moves[e.key];
    if (next === undefined) return;
    e.preventDefault();
    choose(next);
  };

  const shift = (slot: number, id: string) => {
    if (!dragged) return 0;
    if (id === dragged.id) return dragged.dx;
    if (dragged.slot < dropSlot && slot > dragged.slot && slot <= dropSlot) return -step;
    if (dragged.slot > dropSlot && slot < dragged.slot && slot >= dropSlot) return step;
    return 0;
  };

  const rows: { tab: WindowTab; slot: number; gone: boolean }[] = shownTabs.map((tab, slot) => ({ tab, slot, gone: false }));
  for (const l of leaving) if (!rows.some((r) => r.tab.id === l.tab.id)) rows.splice(Math.min(l.slot, rows.length), 0, { tab: l.tab, slot: -1, gone: true });

  const closeLabel = t("windowTabs.closeTab", "Close tab");
  return (
    <div
      ref={refs}
      data-window-tabs={layout}
      className={cn("flex h-full min-w-0 flex-1 items-center", KAESO_WINDOW_TABS_VARIANTS.layout[layout].classes, className)}
    >
      <div role="tablist" aria-label={ariaLabel ?? t("windowTabs.label", "Tabs")} className="flex min-w-0 items-center gap-4" onKeyDown={keyDown}>
        {rows.map(({ tab, slot, gone }) => {
          const front = tab.id === current;
          const width = gone || entering.has(tab.id) ? 0 : plan.width;
          const dx = gone ? 0 : shift(slot, tab.id);
          const lifted = dragged?.id === tab.id;
          return (
            <div
              key={tab.id}
              data-window-tab={tab.id}
              data-window-control=""
              {...(lifted ? { "data-dragging": "" } : {})}
              className={cn("relative h-28 shrink-0 window-tab-motion", (gone || width === 0) && "overflow-hidden", lifted && "z-10")}
              style={{ width, ...(dx ? { transform: `translateX(${dx}px)` } : {}) }}
              {...(gone ? { "aria-hidden": true, inert: true } : {})}
            >
              <span aria-hidden data-window-tab-separator="" className="window-tab-separator" />
              <Menu openOn="context">
                <Menu.Trigger>
                  <div data-window-control="" className="group/wt relative flex h-28 w-full" {...(force ? { "data-force": force } : {})}>
                    <Tooltip content={tab.title} delay={600}>
                      <button
                        ref={(el) => {
                          if (el) buttons.current.set(tab.id, el);
                          else buttons.current.delete(tab.id);
                        }}
                        type="button"
                        role="tab"
                        data-window-control=""
                        aria-selected={front}
                        {...(tab.busy ? { "aria-busy": true } : {})}
                        tabIndex={front ? 0 : -1}
                        {...(force ? { "data-force": force } : {})}
                        className={cn(CONTROL, "w-full min-w-0 cursor-default gap-6 pr-28 pl-8 text-small font-medium", front ? FRONT : QUIET)}
                        onPointerDown={(e) => pointerDown(e, tab.id, slot)}
                        onPointerMove={pointerMove}
                        onPointerUp={pointerEnd}
                        onPointerCancel={pointerEnd}
                        onClick={(e) => {
                          if (suppressClick.current) {
                            suppressClick.current = false;
                            e.preventDefault();
                            return;
                          }
                          if (e.detail === 0 && !front) onSelect(tab.id);
                        }}
                        onAuxClick={(e) => {
                          if (e.button !== 1) return;
                          e.preventDefault();
                          onClose(tab.id);
                        }}
                      >
                        {tab.busy ? <Spinner size="sm" /> : tab.icon && <Icon icon={tab.icon} size="sm" />}
                        <span className="min-w-0 flex-1 truncate text-left">{tab.title}</span>
                      </button>
                    </Tooltip>
                    {/* A tablist owns only tabs, so the pointer's × stays out of the accessibility tree; the keyboard closes a tab
                      from its context menu or with the app's own shortcut. */}
                    <button
                      type="button"
                      tabIndex={-1}
                      aria-hidden
                      aria-label={closeLabel}
                      className="absolute top-1/2 right-6 flex size-16 -translate-y-1/2 items-center justify-center rounded-well text-fg-secondary opacity-0 transition-control group-hover/wt:opacity-100 hover:bg-fill-3 hover:text-fg"
                      onPointerDown={(e) => e.stopPropagation()}
                      onClick={() => onClose(tab.id)}
                    >
                      <Icon icon={icons.close} size="xs" />
                    </button>
                  </div>
                </Menu.Trigger>
                <Menu.Content>
                  <Menu.Item onClick={() => onClose(tab.id)}>{closeLabel}</Menu.Item>
                  {onCloseOthers && (
                    <Menu.Item disabled={tabs.length < 2} onClick={() => onCloseOthers(tab.id)}>
                      {t("windowTabs.closeOtherTabs", "Close other tabs")}
                    </Menu.Item>
                  )}
                  {(onDuplicate || onCopyLink) && <Menu.Separator />}
                  {onDuplicate && <Menu.Item onClick={() => onDuplicate(tab.id)}>{t("windowTabs.duplicateTab", "Duplicate tab")}</Menu.Item>}
                  {onCopyLink && <Menu.Item onClick={() => onCopyLink(tab.id)}>{t("windowTabs.copyLink", "Copy link")}</Menu.Item>}
                </Menu.Content>
              </Menu>
            </div>
          );
        })}
      </div>
      <BandButton label={t("windowTabs.newTab", "New tab")} icon={icons.add} className="ml-4" onClick={onNew} />
      {plan.overflow && (
        <Menu>
          <Menu.Trigger>
            <BandButton label={t("windowTabs.allTabs", "All tabs")} icon={icons.chevronDown} className="ml-4" />
          </Menu.Trigger>
          <Menu.Content align="end" className="max-w-280">
            <Menu.RadioGroup value={current} onValueChange={(id) => onSelect(String(id))}>
              {tabs.map((tab) => (
                <Menu.RadioItem key={tab.id} value={tab.id} closeOnClick {...(tab.icon ? { icon: tab.icon } : {})}>
                  <span className="truncate">{tab.title}</span>
                </Menu.RadioItem>
              ))}
            </Menu.RadioGroup>
          </Menu.Content>
        </Menu>
      )}
    </div>
  );
});
WindowTabs.displayName = "WindowTabs";

interface BandButtonProps {
  label: string;
  icon: IconData;
  className?: string | undefined;
  onClick?: (() => void) | undefined;
  children?: ReactNode | undefined;
}

const BandButton = forwardRef<HTMLButtonElement, BandButtonProps>(function WindowTabsButton({ label, icon, className, onClick, ...props }, ref) {
  return (
    <Tooltip content={label}>
      <button
        ref={ref}
        type="button"
        aria-label={label}
        data-window-control=""
        className={cn(CONTROL, QUIET, "size-28 cursor-default justify-center", className)}
        onClick={onClick}
        {...props}
      >
        <Icon icon={icon} size="sm" />
      </button>
    </Tooltip>
  );
});
BandButton.displayName = "WindowTabs.Button";
