import { createContext, forwardRef, useContext, useEffect, useMemo, useRef, type ReactNode } from "react";
import { Tabs as BaseTabs } from "@base-ui/react/tabs";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { observeResize } from "../../utils/observe-resize.js";
import { Icon, type IconData } from "../icon/icon.js";

export const KAESO_TABS_VARIANTS = {
  variant: {
    underline: {
      classes: "",
      description:
        "Underline tabs for detail pages: 40px, the first label on the content edge like the heading above, 24px apart, a square 2px ink rule under the label that slides along the hairline; hover previews it",
    },
    pill: { classes: "", description: "Header tabs: separate 32px pills, the active one filled; the first pill's edge on the gutter" },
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

const List = forwardRef<HTMLDivElement, TabsListProps>(function TabsList({ className, children, ...props }, ref) {
  const variant = useContext(Ctx);
  const own = useRef<HTMLDivElement | null>(null);
  const refs = useMemo(() => mergeRefs(own, ref), [ref]);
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
    const reveal = () => {
      const tab = el.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]');
      if (!tab || el.scrollWidth <= el.clientWidth) return;
      const pad = parseFloat(getComputedStyle(el).scrollPaddingInlineStart) || 0;
      const row = el.getBoundingClientRect();
      const box = tab.getBoundingClientRect();
      if (box.left < row.left + pad) el.scrollBy({ left: box.left - row.left - pad });
      else if (box.right > row.right - pad) el.scrollBy({ left: box.right - row.right + pad });
    };
    mark();
    reveal();
    el.addEventListener("scroll", mark, { passive: true });
    const stop = observeResize([el, ...el.children], () => {
      mark();
      reveal();
    });
    const watch = new MutationObserver(reveal);
    watch.observe(el, { subtree: true, attributes: true, attributeFilter: ["aria-selected"] });
    return () => {
      el.removeEventListener("scroll", mark);
      stop();
      watch.disconnect();
    };
  }, []);
  return (
    <BaseTabs.List
      ref={refs}
      className={cn(
        "relative flex min-w-0 items-center overflow-x-auto overflow-y-hidden overscroll-x-contain scroll-px-16 scrollbar-none scroll-fade-x",
        variant === "underline" ? "gap-24 hairline-b-strong" : "gap-4 tap-room",
        className,
      )}
      {...props}
    >
      {children}
      {variant === "underline" && (
        <BaseTabs.Indicator className="absolute bottom-0 left-0 flex h-2 w-(--active-tab-width) translate-x-(--active-tab-left) indicator-motion">
          <span className="h-2 flex-1 bg-ink forced-line" />
        </BaseTabs.Indicator>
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
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const Tab = forwardRef<HTMLButtonElement, TabProps>(function TabsTab({ value, children, icon, count, disabled, className, "data-force": force }, ref) {
  const variant = useContext(Ctx);
  return (
    <BaseTabs.Tab
      ref={ref}
      value={value}
      {...(disabled ? { disabled: true } : {})}
      {...(force ? { "data-force": force } : {})}
      className={cn(
        "relative inline-flex shrink-0 cursor-pointer items-center gap-6 text-body font-medium whitespace-nowrap text-fg-secondary transition-control tap-target hover:text-fg selected:text-fg disabled:cursor-not-allowed disabled:text-fg-disabled selected:disabled:text-fg-disabled",
        variant === "underline"
          ? "group/tab h-40 outline-none hover:tab-line-hover active:tab-line-pressed disabled:shadow-none"
          : "h-32 rounded-pill px-12 hover:bg-fill-1 active:bg-fill-2 selected:bg-fill-2 selected:hover:bg-fill-3 selected:active:bg-fill-3 focus-ring-inset",
        className,
      )}
    >
      {variant === "underline" ? (
        <span className="inline-flex h-28 items-center gap-6 rounded-item outline-offset-4 group-focus-visible/tab:outline-2 group-focus-visible/tab:outline-focus group-focus-visible/tab:outline-solid">
          {icon && <Icon icon={icon} size="sm" />}
          {children}
          {count !== undefined && <span className="text-body font-regular text-fg-secondary tabular">{count}</span>}
        </span>
      ) : (
        <>
          {icon && <Icon icon={icon} size="sm" />}
          {children}
          {count !== undefined && <span className="text-body font-regular text-fg-secondary tabular">{count}</span>}
        </>
      )}
    </BaseTabs.Tab>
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
