import { forwardRef, useCallback, useEffect, useState, type ReactNode } from "react";
import { cn } from "./cn.js";
import { usePhone } from "../hooks/use-phone.js";
import { usePhoneSheets } from "../theme/theme-provider.js";
import { useSwipeDismiss } from "./swipe-dismiss.js";

const HANDLE = "[data-layer-handle]";

let watching = 0;
let unwatch: (() => void) | undefined;

// iOS lays its keyboard over the page instead of shrinking it, so whatever stands at the foot of the screen has to be told.
function watchKeyboard(): () => void {
  const view = window.visualViewport;
  if (!view) return () => {};
  if (watching++ === 0) {
    const root = document.documentElement;
    // Zoomed in, the view is smaller without any keyboard, so its height counts at the page's own scale.
    const measure = () =>
      root.style.setProperty("--k-keyboard", `${Math.max(0, Math.round(window.innerHeight - view.height * view.scale - view.offsetTop))}px`);
    measure();
    view.addEventListener("resize", measure);
    view.addEventListener("scroll", measure);
    unwatch = () => {
      view.removeEventListener("resize", measure);
      view.removeEventListener("scroll", measure);
      root.style.removeProperty("--k-keyboard");
    };
  }
  return () => {
    if (--watching === 0) unwatch?.();
  };
}

// Escape goes through the layer's own rules: a dialog with unsaved changes asks, a busy one stays.
function escape(el: Element) {
  const root = document.documentElement;
  const pointer = root.hasAttribute("data-k-pointer");
  el.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
  // It was a finger, not a key: the layer leaves with its motion, and no focus ring appears where it came from.
  if (pointer) root.setAttribute("data-k-pointer", "");
}

const topLayer = () => [...document.querySelectorAll("[data-phone-layer][data-open]")].filter((el) => el.checkVisibility?.() ?? true).at(-1);

/** Whether a layer lies on the page that `closeTopLayer` would ask to close. */
export const hasTopLayer = (): boolean => !!topLayer();

/** Asks the layer on top (a menu, a picker, a dialog, a sheet) to close, for a phone's back gesture; `false` when none is open. */
export function closeTopLayer(): boolean {
  const top = topLayer();
  if (!top) return false;
  escape(top);
  return true;
}

/** What a layer at the foot of a phone's screen shares: it is dragged away by its head and stands on the keyboard. */
export function usePhoneLayer<T extends HTMLElement>(enabled = true): { ref: (el: T | null) => void; phone: boolean } {
  const phone = usePhone() && enabled;
  const [el, setEl] = useState<T | null>(null);
  const close = useCallback(() => {
    if (el) escape(el);
  }, [el]);
  useSwipeDismiss(el, "bottom", close, phone, HANDLE);
  useEffect(() => (phone && el ? watchKeyboard() : undefined), [phone, el]);
  return { ref: setEl, phone };
}

/** For a menu, a select or a popover: `sheet` whether they come from the foot of a phone's screen, `phone` whether this is one now. */
export function usePopupLayer<T extends HTMLElement>(): { ref: (el: T | null) => void; phone: boolean; sheet: boolean } {
  const sheet = usePhoneSheets();
  const layer = usePhoneLayer<T>(sheet);
  return { ...layer, sheet };
}

interface PhoneLayerHeadProps {
  children?: ReactNode | undefined;
  /** The button that closes it, for a layer whose content has none a screen reader could find. */
  close?: ReactNode | undefined;
  className?: string | undefined;
}

/** The head of a phone's layer: the grip it is dragged by, and what it is, since the button that opened it is dimmed. */
export const PhoneLayerHead = forwardRef<HTMLDivElement, PhoneLayerHeadProps>(function PhoneLayerHead({ children, close, className = "px-10" }, ref) {
  return (
    <div
      ref={ref}
      data-layer-handle=""
      role="presentation"
      className={cn(
        "sticky top-0 z-20 flex shrink-0 touch-none flex-col gap-8 bg-raised pt-8 pb-8 text-body font-semibold text-fg select-none sm:hidden",
        className,
      )}
    >
      <span aria-hidden className="h-4 w-36 self-center rounded-pill bg-fill-3 forced-line" />
      {(children || close) && (
        <span className="flex min-w-0 items-center justify-between gap-12">
          {/* The layer carries this name itself. */}
          <span aria-hidden className="min-w-0 truncate">
            {children}
          </span>
          {close}
        </span>
      )}
    </div>
  );
});
PhoneLayerHead.displayName = "PhoneLayerHead";

/** The name of what opened a layer, as a person reads or hears it. */
export function openerName(el: HTMLElement | null | undefined): string | undefined {
  const label = el?.getAttribute("aria-label");
  if (label || !el) return label || undefined;
  const read = el.cloneNode(true) as HTMLElement;
  for (const unread of read.querySelectorAll("[aria-hidden=true]")) unread.remove();
  return read.textContent?.trim() || undefined;
}
