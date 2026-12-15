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
  type HTMLAttributes,
  type ReactNode,
  type RefObject,
} from "react";
import { GutterContent, InsetContent } from "../../utils/inset.js";
import { cn } from "../../utils/cn.js";
import { icons } from "../../icons/vocabulary.js";
import { Button, buttonClasses } from "../button/button.js";
import { useSidebar, BrandWordmark } from "../sidebar/sidebar.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { Icon } from "../icon/icon.js";
import { PortalContainer } from "../../utils/portal-context.js";
import { lazyModule, useLazyModule } from "../../utils/lazy-module.js";
import { whenIdle } from "../../utils/when-idle.js";
import { useUiText } from "../../i18n/context.js";
import { mergeRefs } from "../../utils/merge-refs.js";

export const KAESO_APP_FRAME_VARIANTS = {
  fill: {
    screen: { classes: "h-dvh", description: "Fills the viewport (default)" },
    parent: { classes: "h-full", description: "Fills its container: previews, embedded tools" },
  },
} as const;
export const KAESO_APP_FRAME_DEFAULT_VARIANTS = { fill: "screen" } as const;

const Ctx = createContext<{ openNav: () => void; embedded: boolean; sheetReady: RefObject<boolean> }>({
  openNav: () => undefined,
  embedded: false,
  sheetReady: { current: false },
});
export const useAppFrame = () => useContext(Ctx);

export interface AppFrameProps {
  sidebar: ReactNode;
  children: ReactNode;
  corner?: ReactNode | undefined;
  fill?: keyof typeof KAESO_APP_FRAME_VARIANTS.fill | undefined;
  brandHref?: string | undefined;
  brandLabel?: string | undefined;
  phoneActions?: ReactNode | undefined;
  className?: string | undefined;
}

const Root = forwardRef<HTMLDivElement, AppFrameProps>(function AppFrame(
  { sidebar, children, corner, fill = "screen", brandHref, brandLabel, phoneActions, className },
  ref,
) {
  const [navOpen, setNavOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement | null>(null);
  const sheetReady = useRef(false);
  const mainId = `k-main-${useId().replace(/[^\w-]/g, "")}`;
  const Main = fill === "screen" ? "main" : "div";
  const frame = useMemo(() => ({ openNav: () => setNavOpen(true), embedded: fill === "parent", sheetReady }), [fill]);
  const sheet = (
    <FrameSheet navOpen={navOpen} setNavOpen={setNavOpen} toggle={toggle} ready={sheetReady}>
      {sidebar}
    </FrameSheet>
  );
  return (
    <Ctx.Provider value={frame}>
      <div
        ref={ref}
        data-app-frame={fill}
        className={cn(
          "relative isolate flex w-full flex-col overflow-hidden bg-panel text-fg lg:flex-row lg:bg-chrome",
          KAESO_APP_FRAME_VARIANTS.fill[fill].classes,
          className,
        )}
      >
        <SkipLink target={mainId} />
        <div className="hidden h-full lg:flex">{sidebar}</div>
        <PhoneBar
          banner={fill === "screen"}
          href={brandHref}
          label={brandLabel}
          actions={phoneActions}
          open={navOpen}
          onToggle={() => setNavOpen((o) => !o)}
          toggleRef={toggle}
        />
        <Main
          id={mainId}
          data-sidebar-follows=""
          className="relative flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-panel outline-none safe-area-panel frame-panel lg:my-8 lg:mr-8 lg:rounded-panel lg:shadow-panel"
        >
          {children}
        </Main>
        {corner && <div className={cn(fill === "parent" ? "absolute" : "fixed", "right-16 bottom-16 z-10 flex items-center gap-8")}>{corner}</div>}
        {fill === "parent" ? <PortalContainer className="contents">{sheet}</PortalContainer> : sheet}
      </div>
    </Ctx.Provider>
  );
});
Root.displayName = "AppFrame";

function SkipLink({ target }: { target: string }) {
  const t = useUiText();
  return (
    <a
      href={`#${target}`}
      onClick={(e) => {
        const main = document.getElementById(target);
        if (!main) return;
        e.preventDefault();
        main.setAttribute("tabindex", "-1");
        main.addEventListener("blur", () => main.removeAttribute("tabindex"), { once: true });
        main.focus();
      }}
      className={cn(buttonClasses({ size: "sm" }), "absolute top-16 left-16 z-50 not-focus:sr-only")}
    >
      {t("appFrame.skipToContent", "Skip to content")}
    </a>
  );
}
SkipLink.displayName = "AppFrame.SkipLink";

function PhoneBar({
  banner,
  href,
  label,
  actions,
  open,
  onToggle,
  toggleRef,
}: {
  banner: boolean;
  href: string | undefined;
  label: string | undefined;
  actions: ReactNode;
  open: boolean;
  onToggle: () => void;
  toggleRef: RefObject<HTMLButtonElement | null>;
}) {
  const Bar = banner ? "header" : "div";
  const t = useUiText();
  return (
    <Bar data-phone-bar="" className="shrink-0 bg-panel safe-area-bar lg:hidden">
      <div className="mt-8 flex h-52 items-center justify-between px-gutter">
        <BrandWordmark href={href} label={label} />
        <span className="flex items-center">
          {actions}
          <Button
            variant="ghost"
            size="sm"
            ref={toggleRef}
            icon={icons.sidebar}
            aria-label={t("appFrame.openNavigation", "Open navigation")}
            aria-haspopup="dialog"
            aria-expanded={open}
            tooltip={false}
            onClick={onToggle}
          />
        </span>
      </div>
    </Bar>
  );
}
PhoneBar.displayName = "AppFrame.PhoneBar";

export const PEEK_DELAY = 750;
const PEEK_LEAVE = 160;

const navSheet = lazyModule(() => import("./nav-sheet.js"), { base: () => import.meta.url });

function FrameSheet({
  navOpen,
  setNavOpen,
  toggle,
  ready,
  children,
}: {
  navOpen: boolean;
  setNavOpen: (o: boolean) => void;
  toggle: RefObject<HTMLElement | null>;
  ready: RefObject<boolean>;
  children: ReactNode;
}) {
  const { peeking, setPeeking } = useSidebar();
  const [idle, setIdle] = useState(false);
  useEffect(() => whenIdle(() => setIdle(true)), []);
  const dismiss = useCallback(() => {
    setNavOpen(false);
    setPeeking(false);
  }, [setNavOpen, setPeeking]);
  const NavSheet = useLazyModule(navSheet, idle || navOpen || peeking, () => {
    setIdle(false);
    dismiss();
  })?.NavSheet;
  const pending = (navOpen || peeking) && !NavSheet;
  useLayoutEffect(() => {
    ready.current = !!NavSheet;
  });
  usePendingDismiss(pending, toggle, dismiss);
  if (!NavSheet) return null;
  return (
    <NavSheet
      open={navOpen || peeking}
      peek={peeking && !navOpen}
      {...(navOpen ? { returnFocus: toggle } : {})}
      onOpenChange={(o) => {
        if (!o) dismiss();
      }}
    >
      {children}
    </NavSheet>
  );
}

function usePendingDismiss(pending: boolean, toggle: RefObject<HTMLElement | null>, dismiss: () => void) {
  useEffect(() => {
    if (!pending) return;
    const doc = toggle.current?.ownerDocument ?? document;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      dismiss();
    };
    const onPointerDown = (e: PointerEvent) => {
      if (!toggle.current?.contains(e.target as Node)) dismiss();
    };
    doc.addEventListener("keydown", onKeyDown, true);
    doc.addEventListener("pointerdown", onPointerDown, true);
    return () => {
      doc.removeEventListener("keydown", onKeyDown, true);
      doc.removeEventListener("pointerdown", onPointerDown, true);
    };
  }, [pending, toggle, dismiss]);
}

const MenuButton = forwardRef<HTMLButtonElement, { className?: string | undefined }>(function AppFrameMenuButton({ className }, ref) {
  const { openNav, sheetReady } = useAppFrame();
  const { collapsed, setCollapsed, peeking, setPeeking, shortcut } = useSidebar();
  const intent = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(intent.current), []);
  const t = useUiText();
  const wide = () => typeof window !== "undefined" && window.matchMedia("(min-width: 1024px)").matches;
  const label = collapsed ? t("appFrame.expandSidebar", "Expand sidebar") : t("appFrame.openNavigation", "Open navigation");
  // The sidebar's own quiet 28px square, so the page's title row and the sidebar's head carry the same button.
  return (
    <Tooltip content={label} {...(collapsed && shortcut ? { shortcut: ["["] } : {})}>
      <button
        type="button"
        ref={ref}
        onPointerEnter={() => {
          clearTimeout(intent.current);
          if (collapsed && wide() && !peeking) intent.current = setTimeout(() => setPeeking(true), PEEK_DELAY);
        }}
        onPointerLeave={(e) => {
          clearTimeout(intent.current);
          if (!sheetReady.current || !peeking) return setPeeking(false);
          const doc = e.currentTarget.ownerDocument;
          intent.current = setTimeout(() => {
            if (!doc.querySelector("[data-nav-sheet]")?.matches(":hover")) setPeeking(false);
          }, PEEK_LEAVE);
        }}
        data-sidebar-expand=""
        aria-label={label}
        onClick={(e) => {
          clearTimeout(intent.current);
          if (collapsed && wide()) setCollapsed(false, { animate: e.detail > 0 });
          else openNav();
        }}
        className={cn(
          "relative hidden size-28 shrink-0 cursor-pointer items-center justify-center rounded-sidebar text-fg-secondary transition-control press-scale tap-target hover:bg-fill-2 hover:text-fg active:bg-fill-3 focus-ring",
          collapsed && "lg:inline-flex",
          className,
        )}
      >
        <Icon icon={icons.sidebar} size="sm" />
      </button>
    </Tooltip>
  );
});
MenuButton.displayName = "AppFrame.MenuButton";

export const KAESO_APP_FRAME_BODY_VARIANTS = {
  padding: {
    none: { classes: "", description: "Edge to edge: lists and tables that bring their own row insets (default)" },
    list: { classes: "pt-8 pb-24", description: "A list or table under the header: 8px above the first row; rows bring their own side insets" },
    page: {
      classes: "px-gutter pt-16 pb-48",
      description: "A content page (overviews, charts, sections): the gutter at its sides, 16px under the header, 48px at the end",
    },
  },
} as const;
export const KAESO_APP_FRAME_BODY_DEFAULT_VARIANTS = { padding: "none" } as const;

export interface AppFrameBodyProps extends HTMLAttributes<HTMLDivElement> {
  padding?: keyof typeof KAESO_APP_FRAME_BODY_VARIANTS.padding | undefined;
}

const Body = forwardRef<HTMLDivElement, AppFrameBodyProps>(function AppFrameBody({ className, padding = "none", children, ...props }, ref) {
  const own = useRef<HTMLDivElement | null>(null);
  const refs = useMemo(() => mergeRefs(own, ref), [ref]);
  useEffect(() => {
    const el = own.current;
    if (!el) return;
    let band: Element | null = null;
    const mark = () => {
      const next = el.scrollTop > 0 ? el.previousElementSibling : null;
      if (next === band) return;
      band?.removeAttribute("data-k-content-under");
      next?.setAttribute("data-k-content-under", "");
      band = next;
    };
    mark();
    el.addEventListener("scroll", mark, { passive: true });
    return () => {
      el.removeEventListener("scroll", mark);
      band?.removeAttribute("data-k-content-under");
    };
  }, []);
  return (
    <div
      ref={refs}
      data-frame-body=""
      className={cn("min-h-0 flex-1 overflow-y-auto overscroll-contain scrollbar-quiet", KAESO_APP_FRAME_BODY_VARIANTS.padding[padding].classes, className)}
      {...props}
    >
      <GutterContent padded={padding === "page"}>{children}</GutterContent>
    </div>
  );
});
Body.displayName = "AppFrame.Body";

export interface SettingsPageProps extends Omit<HTMLAttributes<HTMLDivElement>, "title"> {
  title: ReactNode;
  description?: ReactNode | undefined;
  actions?: ReactNode | undefined;
}

const Settings = forwardRef<HTMLDivElement, SettingsPageProps>(function AppFrameSettings({ title, description, actions, className, children, ...props }, ref) {
  return (
    <Body ref={ref} className="relative">
      <MenuButton className="absolute top-12 left-gutter z-10" />
      <div className={cn("w-full px-gutter pt-16 pb-96 lg:mx-auto lg:max-w-settings lg:pt-64", className)} {...props}>
        <header className="flex flex-wrap items-start justify-between gap-x-16 gap-y-8 pb-24 rule-b">
          <h1 className="min-w-0 text-title-lg font-semibold text-fg text-balance sm:flex-1">{title}</h1>
          {actions && <div className="order-last flex min-h-32 shrink-0 items-center gap-8 sm:order-none sm:ml-auto">{actions}</div>}
          {description && <p className="basis-full text-body-lg font-regular text-fg-secondary">{description}</p>}
        </header>
        <div className="mt-8">
          <InsetContent>
            <GutterContent>{children}</GutterContent>
          </InsetContent>
        </div>
      </div>
    </Body>
  );
});
Settings.displayName = "AppFrame.Settings";

export const AppFrame = Object.assign(Root, { MenuButton, Body, Settings });
