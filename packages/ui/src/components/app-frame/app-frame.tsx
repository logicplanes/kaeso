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
  type ReactNode,
  type RefObject,
} from "react";
import { GutterContent, InsetContent } from "../../utils/inset.js";
import { cn } from "../../utils/cn.js";
import { usePhone } from "../../hooks/use-phone.js";
import { icons } from "../../icons/vocabulary.js";
import { Button, buttonClasses } from "../button/button.js";
import { useSidebar, BrandWordmark, PhoneBarLead } from "../sidebar/sidebar.js";
import { PortalContainer } from "../../utils/portal-context.js";
import { lazyModule, useLazyModule } from "../../utils/lazy-module.js";
import { whenIdle } from "../../utils/when-idle.js";
import { useUiText } from "../../i18n/context.js";
import { watchKeyboard } from "../../utils/keyboard.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { PageHeader } from "../page-header/page-header.js";
import { createTops, FrameCtx, useAppFrame, useWide } from "./frame-context.js";

export const KAESO_APP_FRAME_VARIANTS = {
  fill: {
    screen: { classes: "h-dvh", description: "Fills the viewport (default)" },
    parent: { classes: "h-full", description: "Fills its container: previews, embedded tools" },
  },
} as const;
export const KAESO_APP_FRAME_DEFAULT_VARIANTS = { fill: "screen" } as const;

export interface AppFrameProps {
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
  { sidebar, children, corner, fill = "screen", brandHref, brandLabel, wordmark = true, phoneLead, phoneActions, band, bandStart = 0, className },
  ref,
) {
  const wide = useWide();
  const card = useRef<HTMLElement | null>(null);
  const [navOpen, setNavOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement | null>(null);
  const sheetReady = useRef(false);
  const mainId = `k-main-${useId().replace(/[^\w-]/g, "")}`;
  const Main = fill === "screen" ? "main" : "div";
  useEffect(() => (wide || fill === "parent" ? undefined : watchKeyboard()), [wide, fill]);
  const [tops] = useState(createTops);
  const left = useRef(0);
  const frame = useMemo(
    () => ({
      openNav: () => setNavOpen(true),
      closeNav: () => setNavOpen(false),
      toggle,
      navOpen,
      embedded: fill === "parent",
      sheetReady,
      tops,
      left,
    }),
    [fill, navOpen, tops],
  );
  const sheet = (
    <FrameSheet wide={wide} navOpen={navOpen} setNavOpen={setNavOpen} toggle={toggle} ready={sheetReady}>
      {sidebar}
    </FrameSheet>
  );
  return (
    <FrameCtx.Provider value={frame}>
      <div
        ref={ref}
        data-app-frame={fill}
        // What only the frame's bar can show keeps that bar on every page.
        {...(phoneLead || phoneActions ? { "data-keeps-bar": "" } : {})}
        className={cn(
          "relative isolate flex w-full flex-col overflow-hidden bg-panel text-fg lg:flex-row lg:bg-chrome",
          KAESO_APP_FRAME_VARIANTS.fill[fill].classes,
          className,
        )}
      >
        <SkipLink target={mainId} />
        {/* In a small window the sheet draws it when asked, so a phone neither renders nor loads what it would hide. */}
        {wide && <div className="hidden h-full lg:flex">{sidebar}</div>}
        <PhoneBar
          banner={fill === "screen"}
          wordmark={wordmark}
          lead={phoneLead}
          href={brandHref}
          label={brandLabel}
          actions={phoneActions}
          band={wide ? null : band}
          open={navOpen}
          onToggle={() => setNavOpen((o) => !o)}
          toggleRef={toggle}
        />
        <Main
          ref={(el: HTMLElement | null) => {
            card.current = el;
          }}
          id={mainId}
          data-sidebar-follows=""
          className="relative flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden bg-panel outline-none safe-area-panel frame-panel lg:my-8 lg:mr-8 lg:rounded-panel lg:shadow-panel"
        >
          {children}
        </Main>
        {band && wide && (
          <FrameBand card={card} start={bandStart}>
            {band}
          </FrameBand>
        )}
        {corner && <div className={cn(fill === "parent" ? "absolute" : "fixed", "right-16 bottom-16 z-10 flex items-center gap-8")}>{corner}</div>}
        {fill === "parent" ? <PortalContainer className="contents">{sheet}</PortalContainer> : sheet}
      </div>
    </FrameCtx.Provider>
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

// The band above the card, where a desktop app's window keeps its title bar: as wide as the card and starting no further
// left than `start`, clear of the window's own buttons. It follows the card as the sidebar slides, so it is measured, not laid out.
function FrameBand({ card, start, children }: { card: RefObject<HTMLElement | null>; start: number; children: ReactNode }) {
  const band = useRef<HTMLDivElement | null>(null);
  // What the band holds mounts once the band is placed, so it measures the band's real width at once: in a window that
  // starts behind others, a resize observer's frame wouldn't come until the window is shown.
  const [placed, setPlaced] = useState(false);
  useLayoutEffect(() => {
    setPlaced(true);
    const main = card.current;
    const el = band.current;
    if (!main || !el) return;
    const place = () => {
      const left = main.offsetLeft;
      el.style.left = `${left}px`;
      el.style.width = `${main.offsetWidth}px`;
      el.style.height = `${main.offsetTop}px`;
      el.style.paddingLeft = `${Math.max(0, start - left)}px`;
    };
    place();
    const sizes = new ResizeObserver(place);
    sizes.observe(main);
    const root = main.ownerDocument.documentElement;
    const variables = new MutationObserver(place);
    variables.observe(root, { attributes: true, attributeFilter: ["style", "class"] });
    return () => {
      sizes.disconnect();
      variables.disconnect();
    };
  }, [card, start]);
  return (
    <div ref={band} data-frame-band="" className="absolute top-0 flex items-center">
      {placed && children}
    </div>
  );
}
FrameBand.displayName = "AppFrame.Band";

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
  const t = useUiText();
  const controls = (
    <>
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
    </>
  );
  return (
    <Bar data-phone-bar="" className="shrink-0 bg-panel safe-area-bar lg:hidden">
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

export const PEEK_DELAY = 750;
const PEEK_LEAVE = 160;

const navSheet = lazyModule(() => import("./nav-sheet.js"), { base: () => import.meta.url });

function FrameSheet({
  wide,
  navOpen,
  setNavOpen,
  toggle,
  ready,
  children,
}: {
  wide: boolean;
  navOpen: boolean;
  setNavOpen: (o: boolean) => void;
  toggle: RefObject<HTMLElement | null>;
  ready: RefObject<boolean>;
  children: ReactNode;
}) {
  const { peeking, setPeeking } = useSidebar();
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

const MenuButton = forwardRef<HTMLButtonElement, { className?: string | undefined }>(function AppFrameMenuButton({ className }, ref) {
  const { openNav, closeNav, toggle, navOpen, sheetReady, left } = useAppFrame();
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
      el.focus({ preventScroll: true });
    left.current = 0;
    return () => {
      if (el.ownerDocument.activeElement === el) left.current = performance.now();
    };
  }, [toggle, left]);
  const { collapsed, setCollapsed, peeking, setPeeking, shortcut } = useSidebar();
  const intent = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(intent.current), []);
  const t = useUiText();
  return (
    <Button
      variant="ghost"
      size="sm"
      ref={refs}
      onPointerEnter={() => {
        clearTimeout(intent.current);
        if (collapsed && wide && !peeking) intent.current = setTimeout(() => setPeeking(true), PEEK_DELAY);
      }}
      onPointerLeave={(e) => {
        clearTimeout(intent.current);
        if (!sheetReady.current || !peeking) return setPeeking(false);
        const doc = e.currentTarget.ownerDocument;
        intent.current = setTimeout(() => {
          if (!doc.querySelector("[data-nav-sheet]")?.matches(":hover")) setPeeking(false);
        }, PEEK_LEAVE);
      }}
      icon={wide ? icons.sidebar : icons.menu}
      data-sidebar-expand=""
      aria-label={wide && collapsed ? t("appFrame.expandSidebar", "Expand sidebar") : t("appFrame.openNavigation", "Open navigation")}
      {...(wide ? {} : { "aria-haspopup": "dialog" as const, "aria-expanded": navOpen, tooltip: false })}
      shortcut={wide && collapsed && shortcut ? ["["] : undefined}
      onClick={(e) => {
        clearTimeout(intent.current);
        if (collapsed && wide) setCollapsed(false, { animate: e.detail > 0 });
        // Pressed again while the navigation's code is on its way, it takes the press back.
        else if (navOpen) closeNav();
        else {
          toggle.current = e.currentTarget;
          openNav();
        }
      }}
      // In the bar its picture, not its box, stands on the gutter.
      className={cn("max-lg:-ml-8 lg:hidden", collapsed && "lg:inline-flex", className)}
    />
  );
});
MenuButton.displayName = "AppFrame.MenuButton";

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

const Body = forwardRef<HTMLDivElement, AppFrameBodyProps>(function AppFrameBody({ className, padding = "none", top, children, ...props }, ref) {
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
      className={cn("min-h-0 flex-1 overflow-y-auto overscroll-contain scrollbar-quiet", KAESO_APP_FRAME_BODY_VARIANTS.padding[padding].classes, className)}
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
  description?: ReactNode | undefined;
  actions?: ReactNode | undefined;
}

const Settings = forwardRef<HTMLDivElement, SettingsPageProps>(function AppFrameSettings(
  { title, place, description, actions, className, children, ...props },
  ref,
) {
  const phone = usePhone();
  const wide = useWide();
  const about = description && <p className="basis-full text-body text-fg-secondary lg:text-body-lg lg:font-regular">{description}</p>;
  const page = (
    <Body ref={ref} className="relative">
      {wide && <MenuButton className="absolute top-10 left-gutter z-10" />}
      <div className={cn("settings-column w-full px-gutter pt-8 pb-96 lg:pt-56", className)} {...props}>
        {wide ? (
          <header className="flex flex-wrap items-start gap-x-16 gap-y-8">
            <h1 className="min-w-0 flex-1 text-title-lg font-semibold text-fg text-balance">{title}</h1>
            {actions && <div className="flex min-h-32 shrink-0 items-center gap-8">{actions}</div>}
            {about}
          </header>
        ) : (
          about
        )}
        <div className={wide ? "mt-24" : about ? "mt-8" : "-mt-16"}>
          {/* On a phone a list runs from edge to edge here too; a settings' rows keep their card. */}
          <InsetContent inset={!phone}>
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

export const AppFrame = Object.assign(Root, { MenuButton, Body, Settings });
