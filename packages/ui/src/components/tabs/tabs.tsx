import { createContext, forwardRef, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Tabs as BaseTabs } from "@base-ui/react/tabs";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { moveFocus } from "../../utils/move-focus.js";
import { observeResize } from "../../utils/observe-resize.js";
import { useFormatters } from "../../i18n/formatters.js";
import { Icon, type IconData } from "../icon/icon.js";
import { Tooltip } from "../tooltip/tooltip.js";

export const KAESO_TABS_VARIANTS = {
  variant: {
    underline: {
      classes: "",
      description: "A line under the chosen word, its first label on the content's edge: the parts of one thing (default)",
    },
    pill: { classes: "", description: "Filled pills, the first one's edge on the gutter: the views of a page or of its list" },
  },
} as const;
export const KAESO_TABS_DEFAULT_VARIANTS = { variant: "underline" } as const;
type Variant = keyof typeof KAESO_TABS_VARIANTS.variant;

const Ctx = createContext<Variant>("underline");

export interface TabsProps {
  value?: string | undefined;
  defaultValue?: string | undefined;
  onValueChange?: ((value: string) => void) | undefined;
  variant?: Variant | undefined;
  className?: string | undefined;
  children: ReactNode;
}

const Root = forwardRef<HTMLDivElement, TabsProps>(function Tabs(
  { value, defaultValue, onValueChange, variant = KAESO_TABS_DEFAULT_VARIANTS.variant, className, children },
  ref,
) {
  return (
    <Ctx.Provider value={variant}>
      <BaseTabs.Root
        ref={ref}
        {...(value !== undefined ? { value } : {})}
        {...(defaultValue !== undefined ? { defaultValue } : {})}
        {...(onValueChange ? { onValueChange: (v: unknown) => onValueChange(String(v)) } : {})}
        className={cn("flex min-w-0 flex-col", className)}
      >
        {children}
      </BaseTabs.Root>
    </Ctx.Provider>
  );
});
Root.displayName = "Tabs";

export interface TabsListProps {
  className?: string | undefined;
  children: ReactNode;
  "aria-label"?: string | undefined;
}

/** Where a row stood, by its name, when a tab in it was pressed: a page that is drawn anew with every tab brings a row of its own, which goes on from there. */
const pressed = new Map<string, { at: number; scroll: number }>();
const HANDOVER = 10_000;

const slides = () => document.documentElement.hasAttribute("data-k-pointer") && !window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

const List = forwardRef<HTMLDivElement, TabsListProps>(function TabsList({ className, children, ...props }, ref) {
  const variant = useContext(Ctx);
  const own = useRef<HTMLDivElement | null>(null);
  const refs = useMemo(() => mergeRefs(own, ref), [ref]);
  // Base UI leaves out tabs that aren't in the document when they mount, as in a page header, which draws them in an element
  // it places afterwards: no key would reach them. By the second mount, still before the first paint, they are in it.
  const [mount, setMount] = useState(0);
  const label = props["aria-label"];
  useLayoutEffect(() => {
    const el = own.current;
    if (!el?.isConnected) return setMount(1);
    if (!label) return;
    const last = pressed.get(label);
    pressed.delete(label);
    if (!last || performance.now() - last.at > HANDOVER) return;
    el.scrollLeft = last.scroll;
    // Once Base UI knows its tabs, or the arrow keys would go on from the first one.
    queueMicrotask(() => {
      if (el.ownerDocument.activeElement === el.ownerDocument.body)
        moveFocus(el.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]'), { preventScroll: true });
    });
  }, [mount, label]);
  useEffect(() => {
    const el = own.current;
    if (!el) return;
    const mark = () => {
      const end = el.scrollWidth - el.clientWidth - Math.abs(el.scrollLeft);
      el.style.setProperty("--scroll-area-overflow-x-start", `${Math.max(0, Math.abs(el.scrollLeft))}px`);
      el.style.setProperty("--scroll-area-overflow-x-end", `${Math.max(0, end)}px`);
    };
    // A selected tab past the cut edge scrolls in whole, its gutter beside it, rather than sitting half under the fade.
    // Only the row scrolls: scrollIntoView would scroll every ancestor too, so a page whose tabs sit below the first
    // screen jumped down to them as it loaded, and again whenever the row changed size.
    const reveal = (behavior: ScrollBehavior = "auto") => {
      const tab = el.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]');
      if (!tab || el.scrollWidth <= el.clientWidth) return;
      const pad = parseFloat(getComputedStyle(el).scrollPaddingInlineStart) || 0;
      const row = el.getBoundingClientRect();
      const box = tab.getBoundingClientRect();
      if (box.left < row.left + pad) el.scrollBy({ left: box.left - row.left - pad, behavior });
      else if (box.right > row.right - pad) el.scrollBy({ left: box.right - row.right + pad, behavior });
    };
    mark();
    reveal(el.scrollLeft && slides() ? "smooth" : "auto");
    el.addEventListener("scroll", mark, { passive: true });
    // What is observed is measured once as it is; that would cut a slide short.
    let changed = false;
    const stop = observeResize([el, ...el.children], () => {
      mark();
      if (changed) reveal();
      changed = true;
    });
    const watch = new MutationObserver(() => reveal(slides() ? "smooth" : "auto"));
    watch.observe(el, { subtree: true, attributes: true, attributeFilter: ["aria-selected"] });
    return () => {
      el.removeEventListener("scroll", mark);
      stop();
      watch.disconnect();
    };
  }, [mount]);
  return (
    <BaseTabs.List
      key={mount}
      ref={refs}
      onClickCapture={() => label && own.current && pressed.set(label, { at: performance.now(), scroll: own.current.scrollLeft })}
      className={cn(
        "relative flex min-w-0 items-center overflow-x-auto overflow-y-hidden overscroll-x-contain scroll-px-40 scrollbar-none scroll-fade-x",
        variant === "underline" ? "-mx-8 gap-24 px-8 tab-rule" : "gap-4 tap-room",
        className,
      )}
      {...props}
    >
      {children}
      {variant === "underline" && (
        <BaseTabs.Indicator className="absolute bottom-0 left-0 h-2 w-(--active-tab-width) translate-x-(--active-tab-left) bg-ink indicator-motion forced-line" />
      )}
    </BaseTabs.List>
  );
});
List.displayName = "Tabs.List";

export interface TabProps {
  value: string;
  children: ReactNode;
  icon?: IconData | undefined;
  count?: number | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const Tab = forwardRef<HTMLButtonElement, TabProps>(function TabsTab(
  { value, children, icon, count, disabled, disabledReason, className, "data-force": force },
  ref,
) {
  const variant = useContext(Ctx);
  const { formatNumber } = useFormatters();
  // A tab that is off takes no focus, and then nobody at the keyboard would learn why.
  const soft = !!disabled && !!disabledReason;
  const content = (
    <>
      {icon && <Icon icon={icon} size="sm" />}
      {children}
      {count !== undefined && <span className="font-regular text-fg-secondary tabular">{formatNumber(count)}</span>}
    </>
  );
  const tab = (
    <BaseTabs.Tab
      ref={ref}
      value={value}
      {...(soft ? { "aria-disabled": true, onClick: (e) => e.preventBaseUIHandler() } : disabled ? { disabled } : {})}
      {...(force ? { "data-force": force } : {})}
      className={cn(
        "relative inline-flex shrink-0 cursor-pointer items-center gap-6 text-body font-medium whitespace-nowrap text-fg-secondary transition-control tap-target hover:text-fg selected:text-fg disabled:cursor-not-allowed disabled:text-fg-disabled selected:disabled:text-fg-tertiary",
        variant === "underline"
          ? "group/tab h-40 outline-none hover:tab-line-hover active:tab-line-pressed coarse:h-44"
          : "h-32 rounded-pill px-12 hover:bg-fill-1 active:bg-fill-2 selected:bg-fill-2 selected:hover:bg-fill-3 selected:active:bg-fill-3 focus-ring-inset",
        className,
      )}
    >
      {variant === "underline" ? (
        <span className="inline-flex h-28 items-center gap-6 rounded-well outline-offset-4 group-focus-visible/tab:outline-2 group-focus-visible/tab:outline-focus group-focus-visible/tab:outline-solid">
          {content}
        </span>
      ) : (
        content
      )}
    </BaseTabs.Tab>
  );
  if (disabledReason === undefined) return tab;
  return (
    <Tooltip content={soft ? disabledReason : ""} disabled={!soft}>
      {tab}
    </Tooltip>
  );
});
Tab.displayName = "Tabs.Tab";

const Panel = forwardRef<
  HTMLDivElement,
  { value: string; className?: string | undefined; children: ReactNode; keepMounted?: boolean | undefined; "data-force"?: string | undefined }
>(function TabsPanel({ value, className, children, keepMounted, "data-force": force }, ref) {
  return (
    <BaseTabs.Panel
      ref={ref}
      value={value}
      {...(keepMounted ? { keepMounted } : {})}
      {...(force ? { "data-force": force } : {})}
      className={cn("outline-none focus-ring-inset", className)}
    >
      {children}
    </BaseTabs.Panel>
  );
});
Panel.displayName = "Tabs.Panel";

export const Tabs = Object.assign(Root, { List, Tab, Panel });
