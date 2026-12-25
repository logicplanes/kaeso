import { forwardRef, useEffect, useMemo, useRef, useState, type ReactNode, type RefObject } from "react";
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
const LEAVES_NAVIGATION = "a[href], [data-leaves-navigation]";

export interface NavSheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  peek?: boolean | undefined;
  returnFocus?: RefObject<HTMLElement | null> | undefined;
  children: ReactNode;
}

export const NavSheet = forwardRef<HTMLDivElement, NavSheetProps>(function NavSheet({ open, onOpenChange, peek = false, returnFocus, children }, ref) {
  const leave = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const t = useUiText();
  useEffect(() => () => clearTimeout(leave.current), []);
  const sheet = useMemo(() => ({ close: () => onOpenChange(false), peek }), [onOpenChange, peek]);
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
  useSwipeDismiss(swiped, "left", sheet.close, open && !peek);
  const place = contained ? "absolute" : "fixed";
  return (
    <Dialog.Root open={open} onOpenChange={(o: boolean) => onOpenChange(o)} modal={!peek}>
      <Dialog.Portal container={usePortalContainer()}>
        {!peek && <Dialog.Backdrop className={cn(place, "inset-0 z-40 bg-overlay opacity-60 backdrop-motion")} />}
        <Dialog.Popup
          ref={refs}
          aria-label={t("appFrame.navigation", "Navigation")}
          data-side="left"
          data-nav-sheet=""
          {...(peek ? {} : { "data-phone-layer": "" })}
          initialFocus={peek ? false : () => popup.current?.querySelector<HTMLElement>('[aria-current="page"]') ?? true}
          {...(returnFocus ? { finalFocus: returnFocus } : {})}
          className={cn(
            place,
            "top-0 bottom-0 left-0 z-40 flex touch-pan-y touch-pinch-zoom overflow-hidden bg-panel shadow-dialog outline-none safe-area-sheet sheet-motion",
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
