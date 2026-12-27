import {
  forwardRef,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type HTMLAttributes,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
  type RefObject,
} from "react";
import { GutterContent, InsetContent } from "../../utils/inset.js";
import { cn } from "../../utils/cn.js";
import { usePhoneSheet } from "../../hooks/use-phone.js";
import { icons } from "../../icons/vocabulary.js";
import { Button, buttonClasses } from "../button/button.js";
import { useSidebar, BrandWordmark, PhoneBarLead } from "../sidebar/sidebar-state.js";
import { PortalContainer } from "../../utils/portal-context.js";
import { lazyModule, useLazyModule } from "../../utils/lazy-module.js";
import { whenIdle } from "../../utils/when-idle.js";
import { useUiText } from "../../i18n/context.js";
import { watchKeyboard } from "../../utils/keyboard.js";
import { moveFocus } from "../../utils/move-focus.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { PageHeader } from "../page-header/page-header.js";
import type { FrameBandProps } from "./frame-band.js";
import { createTops, FrameCtx, useAppFrame, useWide } from "./frame-context.js";

export const KAESO_APP_FRAME_VARIANTS = {
  fill: {
    screen: { classes: "h-dvh", description: "Fills the viewport (default)" },
    parent: { classes: "h-full", description: "Fills its container: previews, embedded tools" },
  },
} as const;
export const KAESO_APP_FRAME_DEFAULT_VARIANTS = { fill: "screen" } as const;

export interface AppFrameProps {
  /** On a phone the sidebar draws a `PhoneNav`, a menu that fills the screen. */
  phoneScreen?: boolean | undefined;
  sidebar: ReactNode;
  children: ReactNode;
  corner?: ReactNode | undefined;
  fill?: keyof typeof KAESO_APP_FRAME_VARIANTS.fill | undefined;
  brandHref?: string | undefined;
  brandLabel?: string | undefined;
  wordmark?: boolean | undefined;
  phoneLead?: ReactNode | undefined;
  phoneActions?: ReactNode | undefined;
  /** @deprecated The next minor release removes it; the page's own header is the title bar of a desktop app's window. */
  band?: ReactNode | undefined;
  /** @deprecated The next minor release removes it with `band`. */
  bandStart?: number | undefined;
  className?: string | undefined;
}

const Root = forwardRef<HTMLDivElement, AppFrameProps>(function AppFrame(
  { sidebar, children, corner, fill = "screen", brandHref, brandLabel, wordmark = true, phoneLead, phoneActions, band, bandStart = 0, phoneScreen, className },
  ref,
) {
  const wide = useWide(fill === "parent");
  const { railed, collapsed, setCollapsed, overlaid, peeking } = useSidebar();
  const card = useRef<HTMLElement | null>(null);
  const [navOpen, setNavOpen] = useState(false);
  // A window that becomes wide has the sidebar itself.
  if (wide && navOpen) setNavOpen(false);
  const [navBuilt, setNavBuilt] = useState(false);
  // Once the page has long been drawn, or with the first touch of the button.
  useEffect(() => {
    if (!phoneScreen || wide || navBuilt) return;
    let idle: (() => void) | undefined;
    const timer = setTimeout(() => (idle = whenIdle(() => setNavBuilt(true))), BUILD_AFTER);
    return () => {
      clearTimeout(timer);
      idle?.();
    };
  }, [phoneScreen, wide, navBuilt]);
  const toggle = useRef<HTMLButtonElement | null>(null);
  const sheetReady = useRef(false);
  const coming = useRef<(() => void) | null>(null);
  const mainId = `k-main-${useId().replace(/[^\w-]/g, "")}`;
  const Main = fill === "screen" ? "main" : "div";
  useEffect(() => (wide || fill === "parent" ? undefined : watchKeyboard()), [wide, fill]);
  useEffect(() => (fill === "parent" ? undefined : scrollWithKeys(card)), [fill]);
  const [tops] = useState(createTops);
  const left = useRef(0);
  const frame = useMemo(
    () => ({
      openNav: () => {
        coming.current?.();
        const open = () => {
          coming.current = null;
          setNavOpen(true);
        };
        coming.current = phoneScreen && fill !== "parent" ? sendIn(open) : null;
        if (!coming.current) open();
      },
      closeNav: () => {
        coming.current?.();
        coming.current = null;
        setNavOpen(false);
      },
      coming,
      toggle,
      prepareNav: () => setNavBuilt(true),
      navOpen,
      embedded: fill === "parent",
      sheetReady,
      tops,
      left,
    }),
    [fill, navOpen, phoneScreen, tops],
  );
  const sheet = (
    <FrameSheet screen={phoneScreen} built={navBuilt && !wide} wide={wide} navOpen={navOpen} setNavOpen={setNavOpen} toggle={toggle} ready={sheetReady}>
      {sidebar}
    </FrameSheet>
  );
  return (
    <FrameCtx.Provider value={frame}>
      <div
        ref={ref}
        data-app-frame={fill}
        // What stands beside the page or in its place; the styles go by it, and so do the desktop apps around the console.
        data-frame-nav={railed ? (wide ? "sidebar" : "phone") : undefined}
        // What only the frame's bar can show keeps that bar on every page.
        data-keeps-bar={phoneLead || phoneActions ? "" : undefined}
        className={cn("relative isolate flex w-full overflow-hidden text-fg frame-ground", KAESO_APP_FRAME_VARIANTS.fill[fill].classes, className)}
      >
        <SkipLink target={mainId} />
        {/* In a small window the sheet draws it when asked, so a phone neither renders nor loads what it would hide. */}
        {wide && <div className={cn("h-full", railed ? "flex" : "hidden beside:flex")}>{sidebar}</div>}
        <PhoneBar
          banner={fill === "screen"}
          wordmark={wordmark}
          lead={phoneLead}
          href={brandHref}
          label={brandLabel}
          actions={phoneActions}
          band={wide ? null : band}
          open={navOpen}
          // Hidden beside a rail, it is still what installed apps press for "Show Sidebar" in a small window.
          onToggle={() => (wide ? setCollapsed(overlaid ? peeking : !collapsed) : setNavOpen((o) => !o))}
          toggleRef={toggle}
        />
        <Main
          ref={(el: HTMLElement | null) => {
            card.current = el;
          }}
          id={mainId}
          data-sidebar-follows=""
          className="relative flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-panel safe-area-panel frame-panel"
        >
          {children}
        </Main>
        {band && wide && (
          <Band card={card} start={bandStart}>
            {band}
          </Band>
        )}
        {corner && <div className={cn(fill === "parent" ? "absolute" : "fixed", "right-16 bottom-16 z-10 flex items-center gap-8")}>{corner}</div>}
        {fill === "parent" ? <PortalContainer className="contents">{sheet}</PortalContainer> : sheet}
      </div>
    </FrameCtx.Provider>
  );
});
Root.displayName = "AppFrame";

// A phone's menu that waits beside the screen is there with the tap, and React opens it right after: its work takes a slow
// phone longer than a finger should wait for an answer. Gives what takes it back, or null where there was none to show.
function sendIn(open: () => void): (() => void) | null {
  const menu = document.querySelector<HTMLElement>("[data-nav-sheet][data-waiting]");
  if (!menu) return null;
  menu.style.transform = "";
  menu.setAttribute("data-entering", "");
  // Not in the same frame, which would then be painted only after that work.
  let timer: ReturnType<typeof setTimeout> | undefined;
  const frame = requestAnimationFrame(() => (timer = setTimeout(open)));
  return () => {
    cancelAnimationFrame(frame);
    clearTimeout(timer);
    menu.removeAttribute("data-entering");
  };
}

/** Focuses what a person can't tab to, for as long as the focus stays there. */
function lendFocus(el: HTMLElement) {
  if (!el.hasAttribute("tabindex")) {
    el.setAttribute("tabindex", "-1");
    el.addEventListener("blur", () => el.removeAttribute("tabindex"), { once: true });
  }
  el.focus({ preventScroll: true });
}

const SCROLLS = new Set([" ", "PageDown", "PageUp", "End", "Home", "ArrowDown", "ArrowUp"]);

// A key scrolls what holds the focus, and this page scrolls in its body instead of the window: with nothing focused, on the panel
// after "Skip to content" or on the link just clicked in the navigation, it would scroll nothing.
function scrollWithKeys(card: RefObject<HTMLElement | null>) {
  // Until the next key: from then on a link has the focus because the keyboard brought it there. Chrome calls it
  // `:focus-visible` with that key already.
  let clicked: Element | null = null;
  const onClick = (e: MouseEvent) => {
    clicked = e.detail > 0 ? (e.target as Element).closest("[data-sidebar-root] a[href]") : null;
  };
  const onKeyDown = (e: KeyboardEvent) => {
    const link = clicked;
    clicked = null;
    if (!SCROLLS.has(e.key) || e.defaultPrevented) return;
    const at = document.activeElement;
    if (at && at !== document.body && at !== card.current && at !== link) return;
    const body = card.current?.querySelector<HTMLElement>("[data-frame-body]");
    if (body && !document.querySelector("[data-backdrop]")) lendFocus(body);
  };
  document.addEventListener("click", onClick, true);
  document.addEventListener("keydown", onKeyDown);
  return () => {
    document.removeEventListener("click", onClick, true);
    document.removeEventListener("keydown", onKeyDown);
  };
}

function SkipLink({ target }: { target: string }) {
  const t = useUiText();
  return (
    <a
      href={`#${target}`}
      onClick={(e) => {
        const main = document.getElementById(target);
        if (!main) return;
        e.preventDefault();
        lendFocus(main);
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
  wordmark,
  lead,
  href,
  label,
  actions,
  band,
  open,
  onToggle,
  toggleRef,
}: {
  banner: boolean;
  wordmark: boolean;
  lead: ReactNode;
  href: string | undefined;
  label: string | undefined;
  actions: ReactNode;
  band: ReactNode;
  open: boolean;
  onToggle: () => void;
  toggleRef: RefObject<HTMLButtonElement | null>;
}) {
  const Bar = banner ? "header" : "div";
  const wide = useWide();
  const { railed } = useSidebar();
  const t = useUiText();
  const controls = (
    <>
      {actions}
      <Button
        variant="ghost"
        size="sm"
        ref={toggleRef}
        icon={icons.menu}
        aria-label={t("appFrame.openNavigation", "Open navigation")}
        aria-haspopup="dialog"
        aria-expanded={open}
        tooltip={false}
        onClick={onToggle}
      />
    </>
  );
  return (
    <Bar data-phone-bar="" className={cn("shrink-0 bg-panel safe-area-bar", railed ? wide && "hidden" : "beside:hidden")}>
      {band ? (
        // A desktop app's tabs take the bar's room; the organization's switcher stays in the navigation sheet.
        <div className={cn("mt-8 flex h-52 items-center px-gutter", wordmark ? "justify-between" : "justify-end")}>
          {wordmark && <BrandWordmark href={href} label={label} />}
          <div data-frame-band="" className="flex h-full min-w-0 flex-1 items-center">
            {band}
          </div>
          <span className="flex items-center">{controls}</span>
        </div>
      ) : (
        <div className="phone-bar-line">
          {lead ? (
            <span>
              <PhoneBarLead>{lead}</PhoneBarLead>
            </span>
          ) : (
            wordmark && <BrandWordmark href={href} label={label} />
          )}
          <span>{controls}</span>
        </div>
      )}
    </Bar>
  );
}
PhoneBar.displayName = "AppFrame.PhoneBar";

const BUILD_AFTER = 1500;
export const PEEK_DELAY = 750;
const PEEK_LEAVE = 160;

const frameBand = lazyModule(() => import("./frame-band.js"), { base: () => import.meta.url });

function Band(props: FrameBandProps) {
  const FrameBand = useLazyModule(frameBand, true, () => undefined)?.FrameBand;
  return FrameBand ? <FrameBand {...props} /> : null;
}

const navSheet = lazyModule(() => import("./nav-sheet.js"), { base: () => import.meta.url });

function FrameSheet({
  screen,
  built,
  wide,
  navOpen,
  setNavOpen,
  toggle,
  ready,
  children,
}: {
  screen: boolean | undefined;
  built: boolean;
  wide: boolean;
  navOpen: boolean;
  setNavOpen: (o: boolean) => void;
  toggle: RefObject<HTMLElement | null>;
  ready: RefObject<boolean>;
  children: ReactNode;
}) {
  const { peeking: peeked, setPeeking, railed } = useSidebar();
  const peeking = peeked && !railed;
  const [idle, setIdle] = useState(false);
  // In a small window the sheet is the way to every other page, and a phone that still draws isn't idle for seconds.
  useEffect(() => (wide ? whenIdle(() => setIdle(true)) : setIdle(true)), [wide]);
  const dismiss = useCallback(() => {
    setNavOpen(false);
    setPeeking(false);
  }, [setNavOpen, setPeeking]);
  const NavSheet = useLazyModule(navSheet, idle || navOpen || peeking, () => {
    setIdle(false);
    dismiss();
  })?.NavSheet;
  const pending = (navOpen || peeking) && !NavSheet;
  // Known until it has closed, since only then the focus goes back: to the button that opened it, and nowhere after a peek.
  const [asked, setAsked] = useState(false);
  if ((navOpen || peeking) && asked !== navOpen) setAsked(navOpen);
  useLayoutEffect(() => {
    ready.current = !!NavSheet;
  });
  usePendingDismiss(pending, toggle, dismiss);
  if (!NavSheet) return null;
  return (
    <NavSheet
      open={navOpen || peeking}
      peek={peeking && !navOpen}
      screen={screen}
      built={built}
      {...(asked ? { returnFocus: toggle } : {})}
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

/** How long the next page may take to bring its own menu button. */
const HANDOVER = 10_000;

// No place at all, so the next one differs from it.
const AWAY = { x: NaN, y: NaN };

export interface AppFrameMenuButtonProps {
  floating?: boolean | undefined;
  className?: string | undefined;
}

export const MenuButton = forwardRef<HTMLButtonElement, AppFrameMenuButtonProps>(function AppFrameMenuButton({ floating = false, className }, ref) {
  const { openNav, closeNav, coming, prepareNav, toggle, navOpen, sheetReady, left } = useAppFrame();
  const wide = useWide();
  const own = useRef<HTMLButtonElement | null>(null);
  const refs = useMemo(() => mergeRefs(own, ref), [ref]);
  // A page takes its button with it. When a link in the navigation was followed, the next page's button is where the focus
  // goes as the navigation closes, or takes it over if the first one had it back already.
  useLayoutEffect(() => {
    const el = own.current;
    if (!el) return;
    if (toggle.current && !toggle.current.isConnected) toggle.current = el;
    if (left.current && performance.now() - left.current < HANDOVER && el.ownerDocument.activeElement === el.ownerDocument.body)
      moveFocus(el, { preventScroll: true });
    left.current = 0;
    return () => {
      if (el.ownerDocument.activeElement === el) left.current = performance.now();
    };
  }, [toggle, left]);
  const { collapsed, setCollapsed, peeking, setPeeking, shortcut, railed } = useSidebar();
  const intent = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(intent.current), []);
  // Where the pointer was last. A panel that closes over a pointer at rest leaves it on the button, and the browser says it came.
  const last = useRef(AWAY);
  const still = ({ clientX: x, clientY: y }: { clientX: number; clientY: number }) => {
    const was = last.current;
    last.current = { x, y };
    return x - was.x === 0 && y - was.y === 0;
  };
  useEffect(() => {
    if (!peeking) return;
    const doc = own.current?.ownerDocument ?? document;
    doc.addEventListener("pointermove", still, true);
    return () => doc.removeEventListener("pointermove", still, true);
  }, [peeking]);
  const clear = () => {
    clearTimeout(intent.current);
    intent.current = undefined;
  };
  const rest = (e: ReactPointerEvent) => {
    if (still(e) || intent.current || !collapsed || !wide || peeking) return;
    intent.current = setTimeout(() => {
      intent.current = undefined;
      setPeeking(true);
    }, PEEK_DELAY);
  };
  const t = useUiText();
  const button = (
    <Button
      variant="ghost"
      size="sm"
      ref={refs}
      onPointerDown={wide ? undefined : prepareNav}
      onPointerEnter={(e) => {
        clear();
        rest(e);
      }}
      onPointerMove={rest}
      onPointerLeave={(e) => {
        clear();
        if ((!railed && !sheetReady.current) || !peeking) {
          last.current = AWAY;
          return setPeeking(false);
        }
        const doc = e.currentTarget.ownerDocument;
        intent.current = setTimeout(() => {
          if (!doc.querySelector("[data-nav-sheet], [data-panel-over]")?.matches(":hover")) setPeeking(false);
        }, PEEK_LEAVE);
      }}
      icon={wide ? icons.sidebar : icons.menu}
      data-sidebar-expand=""
      aria-label={wide && collapsed ? t("appFrame.expandSidebar", "Expand sidebar") : t("appFrame.openNavigation", "Open navigation")}
      {...(wide ? {} : { "aria-haspopup": "dialog" as const, "aria-expanded": navOpen, tooltip: false })}
      shortcut={wide && collapsed && shortcut ? ["["] : undefined}
      onClick={(e) => {
        clear();
        if (collapsed && wide) setCollapsed(false, { animate: e.detail > 0 });
        // Pressed again while the navigation or its code is on its way, it takes the press back.
        else if (navOpen || coming.current) closeNav();
        else {
          toggle.current = e.currentTarget;
          openNav();
        }
      }}
      // In the bar its picture, not its box, stands on the gutter.
      className={cn(
        "bar:-ml-8",
        floating && "absolute top-10 left-gutter",
        railed ? wide && !collapsed && "hidden" : cn("beside:hidden", collapsed && "beside:inline-flex"),
        className,
      )}
    />
  );
  // It takes no room, and stays while the page scrolls where the page's column leaves it some at its side.
  return floating ? <div className="relative top-0 z-10 h-0 shrink-0 beside:sticky">{button}</div> : button;
});
MenuButton.displayName = "AppFrame.MenuButton";

export interface AppFrameBackButtonProps {
  label: string;
  href?: string | undefined;
  onClick?: (() => void) | undefined;
}

const BackButton = forwardRef<HTMLButtonElement, AppFrameBackButtonProps>(function AppFrameBackButton({ label, href, onClick }, ref) {
  const wide = useWide();
  const { left } = useAppFrame();
  const own = useRef<HTMLButtonElement | null>(null);
  const refs = useMemo(() => mergeRefs(own, ref), [ref]);
  // Followed with the keyboard, it leaves the focus to the next page's menu button.
  useLayoutEffect(() => {
    const el = own.current;
    return () => {
      if (el?.matches(":focus-visible")) left.current = performance.now();
    };
  }, [left]);
  return (
    <>
      {wide && <MenuButton />}
      <Button
        ref={refs}
        variant="ghost"
        size="sm"
        icon={icons.chevronLeft}
        aria-label={label}
        data-leads-back=""
        className="-ml-8"
        {...(href ? { href } : {})}
        {...(onClick ? { onClick } : {})}
      />
    </>
  );
});
BackButton.displayName = "AppFrame.BackButton";

export const KAESO_APP_FRAME_BODY_VARIANTS = {
  padding: {
    none: { classes: "", description: "Edge to edge: lists and tables that bring their own row insets (default)" },
    list: {
      classes: "pt-8 pb-24 [--k-body-top:8px]",
      description: "A list or table under the header: 8px above the first row; rows bring their own side insets",
    },
    page: {
      classes: "px-gutter pt-16 pb-48 [--k-body-top:16px]",
      description: "A content page (overviews, charts, sections): the gutter at its sides, 16px under the header, 48px at the end",
    },
    cards: {
      classes: "px-gutter pt-4 pb-48 [--k-body-top:4px]",
      description: "Cards under the header, such as an overview's: as `page`, but the first card starts 4px under it",
    },
  },
} as const;
export const KAESO_APP_FRAME_BODY_DEFAULT_VARIANTS = { padding: "none" } as const;

export interface AppFrameBodyProps extends HTMLAttributes<HTMLDivElement> {
  padding?: keyof typeof KAESO_APP_FRAME_BODY_VARIANTS.padding | undefined;
  top?: ReactNode | undefined;
}

export const Body = forwardRef<HTMLDivElement, AppFrameBodyProps>(function AppFrameBody({ className, padding = "none", top, children, ...props }, ref) {
  const wide = useWide();
  const { tops } = useAppFrame();
  const slot = useRef<HTMLDivElement | null>(null);
  useLayoutEffect(() => (slot.current ? tops.body(slot.current) : undefined), [tops, wide]);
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
  const body = (
    <div
      ref={refs}
      data-frame-body=""
      className={cn(
        "relative min-h-0 flex-1 overflow-y-auto overscroll-contain scrollbar-quiet",
        props.tabIndex === undefined && "outline-none",
        KAESO_APP_FRAME_BODY_VARIANTS.padding[padding].classes,
        className,
      )}
      {...props}
    >
      {!wide && (
        <div className="phone-top">
          <div ref={slot} />
          {top && <div className="phone-top-bar">{top}</div>}
        </div>
      )}
      <GutterContent padded={padding === "page" || padding === "cards"}>{children}</GutterContent>
    </div>
  );
  // The body keeps its place among its siblings at every width and whether or not there is a top, so neither a turned
  // tablet nor a toolbar that appears draws the page anew and loses what was typed in it.
  return (
    <>
      {wide ? top : null}
      {body}
    </>
  );
});
Body.displayName = "AppFrame.Body";

export interface SettingsPageProps extends Omit<HTMLAttributes<HTMLDivElement>, "title"> {
  title: ReactNode;
  place?: ReactNode | undefined;
  /** @deprecated The next minor release removes it; begin with the content and say it beside the section it is about, or in the empty state. */
  description?: ReactNode | undefined;
  actions?: ReactNode | undefined;
}

export const Settings = forwardRef<HTMLDivElement, SettingsPageProps>(function AppFrameSettings(
  { title, place, description, actions, className, children, ...props },
  ref,
) {
  const phone = usePhoneSheet();
  const wide = useWide();
  const Heading = useAppFrame().embedded ? "h2" : "h1";
  const about = description && <p className={cn("basis-full text-fg-secondary", wide ? "text-body-lg font-regular" : "text-body")}>{description}</p>;
  const page = (
    <Body ref={ref}>
      {wide && <MenuButton floating />}
      {/* The app for Mac finds the page's title by `settings-column`, which draws nothing. */}
      <div className={cn("settings-column w-full px-gutter pb-96", wide ? "mx-auto max-w-settings pt-56" : about && "pt-8", className)} {...props}>
        {wide ? (
          <header data-settings-head="" className="flex flex-wrap items-start gap-x-16 gap-y-8">
            <Heading className="min-w-0 flex-1 text-title-lg font-semibold text-fg text-balance">{title}</Heading>
            {actions && <div className="flex min-h-32 shrink-0 items-center gap-8">{actions}</div>}
            {about}
          </header>
        ) : (
          about
        )}
        <div className={about ? (wide ? "mt-24" : "mt-8") : wide ? "pt-16" : undefined}>
          {/* On a phone a list runs from edge to edge here too; a settings' rows keep their card. */}
          <InsetContent inset={!phone} starts={!about}>
            <GutterContent>{children}</GutterContent>
          </InsetContent>
        </div>
      </div>
    </Body>
  );
  return (
    <>
      {wide ? null : <PageHeader start={<MenuButton />} title={title} place={place} actions={actions} />}
      {page}
    </>
  );
});
Settings.displayName = "AppFrame.Settings";

export const AppFrame = Object.assign(Root, { MenuButton, BackButton, Body, Settings });
