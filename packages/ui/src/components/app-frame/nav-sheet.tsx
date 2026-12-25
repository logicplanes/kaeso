import { forwardRef, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type HTMLAttributes, type ReactNode, type RefObject } from "react";
import { Dialog } from "@base-ui/react/dialog";
import { usePortalContainer } from "../../utils/portal-context.js";
import { SidebarFloatingContext, SidebarSheetContext } from "../sidebar/sidebar-context.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { cn } from "../../utils/cn.js";
import { useSwipeDismiss } from "../../utils/swipe-dismiss.js";
import { useUiText } from "../../i18n/context.js";

const PEEK_LEAVE = 160;

// Clicks from a switcher's menu bubble here through the portal too, so its links leave the
// navigation like the sidebar's own; its other items close it through the menu (`item-press`).
// An area of an app's rail only shows its pages here.
const LEAVES_NAVIGATION = "a[href]:not([data-area]), [data-leaves-navigation]";

export interface NavSheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  peek?: boolean | undefined;
  returnFocus?: RefObject<HTMLElement | null> | undefined;
  /** It holds a `PhoneNav`, which fills the screen, instead of the sidebar itself. */
  screen?: boolean | undefined;
  /** Keep it built while it is closed. */
  built?: boolean | undefined;
  children: ReactNode;
}

// Closed it isn't taken out of the layout, only out of sight and reach, so opening it lays out nothing. Nor is it a dialog
// then: the console's shortcuts, other dialogs and the apps for Mac look for one in the page and take it for open.
function waiting({ hidden, ...props }: HTMLAttributes<HTMLDivElement>) {
  if (!hidden) return <div {...props} />;
  const { role: _role, "aria-label": _name, "aria-labelledby": _by, "aria-modal": _modal, ...rest } = props;
  return <div {...rest} data-waiting="" inert aria-hidden />;
}

export const NavSheet = forwardRef<HTMLDivElement, NavSheetProps>(function NavSheet(
  { open, onOpenChange, peek = false, returnFocus, screen = false, built = false, children },
  ref,
) {
  const leave = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const t = useUiText();
  useEffect(() => () => clearTimeout(leave.current), []);
  const sheet = useMemo(() => ({ close: () => onOpenChange(false), peek, open }), [onOpenChange, peek, open]);
  useEffect(() => {
    if (!open || peek || typeof window === "undefined") return;
    const wide = window.matchMedia("(min-width: 1024px)");
    const onChange = () => wide.matches && onOpenChange(false);
    onChange();
    wide.addEventListener("change", onChange);
    return () => wide.removeEventListener("change", onChange);
  }, [open, peek, onOpenChange]);
  const popup = useRef<HTMLDivElement | null>(null);
  const [contained, setContained] = useState(false);
  const [swiped, setSwiped] = useState<HTMLDivElement | null>(null);
  const refs = useMemo(
    () =>
      mergeRefs(popup, ref, setSwiped, (el: HTMLDivElement | null) => {
        if (el) setContained(!!el.closest('[data-app-frame="parent"]'));
      }),
    [ref],
  );
  // Swiped away it stays where the finger left it, outside the screen; it opens from there, not to there.
  useLayoutEffect(() => {
    if (!open || !popup.current) return;
    popup.current.style.transform = "";
    popup.current.removeAttribute("data-entering");
  }, [open]);
  // What lies behind comes back with the finger.
  const behind = useCallback((out: number | null) => {
    const frame = document.querySelector<HTMLElement>("[data-app-frame]:is([data-nav-open], [data-nav-dragged])");
    frame?.toggleAttribute("data-nav-dragged", out !== null);
    if (out === null) frame?.style.removeProperty("--k-nav-out");
    else frame?.style.setProperty("--k-nav-out", String(out));
  }, []);
  useSwipeDismiss(swiped, "left", sheet.close, open && !peek, undefined, screen ? behind : undefined);
  const place = contained ? "absolute" : "fixed";
  return (
    <Dialog.Root open={open} onOpenChange={(o: boolean) => onOpenChange(o)} modal={screen ? "trap-focus" : !peek}>
      {/* A phone's menu is built before it is asked for, so a slow phone moves it with the tap instead of after it. */}
      <Dialog.Portal container={usePortalContainer()} keepMounted={screen && built}>
        {!peek && <Dialog.Backdrop data-backdrop="" className={cn(place, "inset-0 z-40 bg-overlay opacity-60 backdrop-motion")} />}
        <Dialog.Popup
          ref={refs}
          aria-label={t("appFrame.navigation", "Navigation")}
          data-side="left"
          data-nav-sheet=""
          {...(screen ? { render: waiting, ...(built ? { "data-built": "" } : {}) } : {})}
          {...(peek ? {} : { "data-phone-layer": "" })}
          initialFocus={
            peek
              ? false
              : () =>
                  popup.current?.querySelector<HTMLElement>('li [aria-current="page"]') ??
                  popup.current?.querySelector<HTMLElement>('[aria-current="page"]') ??
                  true
          }
          {...(returnFocus ? { finalFocus: returnFocus } : {})}
          className={cn(
            place,
            "z-40 flex touch-pan-y touch-pinch-zoom overflow-hidden shadow-dialog outline-none",
            "top-0 bottom-0 left-0 bg-panel",
            screen ? "phone-screen" : "safe-area-sheet sheet-motion",
          )}
          onClick={(e) => {
            if ((e.target as HTMLElement).closest(LEAVES_NAVIGATION)) onOpenChange(false);
          }}
          onPointerEnter={() => clearTimeout(leave.current)}
          onPointerLeave={() => {
            if (!peek) return;
            leave.current = setTimeout(() => onOpenChange(false), PEEK_LEAVE);
          }}
        >
          <SidebarFloatingContext.Provider value>
            <SidebarSheetContext.Provider value={sheet}>{children}</SidebarSheetContext.Provider>
          </SidebarFloatingContext.Provider>
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
});
NavSheet.displayName = "NavSheet";
