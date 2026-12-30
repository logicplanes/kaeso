import { forwardRef, useEffect, useLayoutEffect, useMemo, useRef, useState, type FocusEvent, type RefObject } from "react";
import { Tooltip as BaseTooltip } from "@base-ui/react/tooltip";
import { mergeProps } from "@base-ui/react/merge-props";
import { pageBoundary, usePortalContainer } from "../../utils/portal-context.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { focusMoves } from "../../utils/move-focus.js";
import { hearWhatIsDone, isPointedAt, isWalkedTo } from "./last-done.js";
import { TooltipSurface, type TooltipSurfaceProps } from "./tooltip-surface.js";
import { KAESO_TOOLTIP_DEFAULT_VARIANTS, type TooltipProps } from "./tooltip.js";
import type { TriggerProps, TriggerPropsStore } from "./trigger-props.js";

export function TooltipRoot({
  content,
  shortcut,
  triggerProps,
  here,
  side = KAESO_TOOLTIP_DEFAULT_VARIANTS.side,
  open: given,
  defaultOpen,
  onOpenChange,
  disabled,
  delay,
  sideOffset = 8,
}: TooltipProps & { triggerProps: TriggerPropsStore; here: RefObject<Event | null> }) {
  const [own, setOwn] = useState(() => defaultOpen ?? cameBefore(here.current));
  const open = given ?? own;
  // It leaves with the words it had, also where what it says changes back as it goes.
  const [last, setLast] = useState(content);
  if (open && last !== content) setLast(content);
  const change = (to: boolean) => {
    setOwn(to);
    onOpenChange?.(to);
  };
  const press = usePress(triggerProps, open, change);
  const byFinger = useRef(false);
  useEffect(hearWhatIsDone, []);
  return (
    <BaseTooltip.Root
      open={open}
      onOpenChange={(to: boolean, details: BaseTooltip.Root.ChangeEventDetails) => {
        // Asked for by nobody: a menu, a dialog or a page that goes gave the focus back, or left the pointer over the trigger.
        if (to && details.reason === "trigger-focus" && !isWalkedTo()) return details.cancel();
        if (to && details.reason === "trigger-hover" && !isPointedAt(triggerProps.element())) return details.cancel();
        if (to ? press.current === "acts" : press.current === "explains" && details.reason === "trigger-press") return details.cancel();
        change(to);
      }}
      {...(disabled !== undefined ? { disabled } : {})}
    >
      <BaseTooltip.Trigger render={(props) => <HandOver store={triggerProps} props={props} />} {...(delay !== undefined ? { delay } : {})} />
      <BaseTooltip.Portal container={usePortalContainer()}>
        <BaseTooltip.Positioner
          positionMethod="fixed"
          collisionBoundary={pageBoundary()}
          side={side}
          sideOffset={sideOffset}
          collisionPadding={16}
          className="z-70"
        >
          <BaseTooltip.Popup
            onPointerDown={(e) => void (byFinger.current = e.pointerType === "touch")}
            // A press on it is meant for nothing under it or around its trigger, such as a row; a finger's puts it away.
            onClick={(e) => {
              e.stopPropagation();
              if (byFinger.current) change(false);
            }}
            render={
              <TooltipPlate
                className="popup-motion away"
                style={{ maxWidth: "min(var(--k-width-tooltip), var(--available-width, 100vw))" }}
                shortcut={shortcut}
              />
            }
          >
            {open ? content : last}
          </BaseTooltip.Popup>
        </BaseTooltip.Positioner>
      </BaseTooltip.Portal>
    </BaseTooltip.Root>
  );
}
TooltipRoot.displayName = "Tooltip.Root";

/** Lines that break leave room at their end which no word fills. The plate gives it back, so its two sides are even. */
const TooltipPlate = forwardRef<HTMLDivElement, TooltipSurfaceProps>(function TooltipPlate({ children, ...props }, ref) {
  const plate = useRef<HTMLDivElement>(null);
  const merged = useMemo(() => mergeRefs(ref, plate), [ref]);
  useLayoutEffect(() => {
    const el = plate.current;
    const text = el?.firstElementChild as HTMLElement | null | undefined;
    if (!el || !text) return;
    text.style.width = "";
    const lines = document.createRange();
    lines.selectNodeContents(text);
    // It is measured on its way in, a little smaller than it will be.
    const width = (lines.getBoundingClientRect().width * el.offsetWidth) / el.getBoundingClientRect().width;
    if (width) text.style.width = `${Math.ceil(width)}px`;
  }, [children]);
  return (
    <TooltipSurface ref={merged} {...props}>
      {children}
    </TooltipSurface>
  );
});
TooltipPlate.displayName = "Tooltip.Plate";

/** Whether what came to the trigger before this code was there would have opened it: not a finger, nor a focus without its ring. */
function cameBefore(e: Event | null): boolean {
  if (e?.type.startsWith("focus")) return (e.target as Element).matches(":focus-visible");
  return !!e && (e as globalThis.PointerEvent).pointerType !== "touch";
}

const CONTROL =
  "a[href], button, input, select, textarea, label, summary, [role=button], [role=checkbox], [role=radio], [role=switch], [role=tab], [role=option], [role^=menuitem]";

/** Whether a press on the trigger does something: it is a control that is on, stands in one, or in a row that opens (its hand says so). */
function acts(trigger: Element, target: Element): boolean {
  const control = target.closest(CONTROL);
  return control ? control.getAttribute("aria-disabled") !== "true" : getComputedStyle(trigger).cursor === "pointer";
}

/** What a press on the trigger means, until the pointer or the focus has left it for something else (a finger's pointer leaves
    before its click comes, so that doesn't count). On one that acts, a person knows what it is: its tooltip stays away, also when
    a menu it opened gives the focus back. On one that only says something, such as a badge with a reason or a control that is off,
    the press asks for the tooltip. That is also how a finger gets to read it, which can't rest on anything; its second press closes it. */
function usePress(trigger: TriggerPropsStore, open: boolean, change: (open: boolean) => void) {
  const pressed = useRef<"acts" | "explains" | null>(null);
  const now = useRef({ open, change });
  useLayoutEffect(() => {
    now.current = { open, change };
  });
  useEffect(() => {
    const el = trigger.element();
    if (!el) return;
    let next: boolean | null = null;
    const press = (e: Event) => {
      const target = e.target as Element;
      const own = target.closest("[data-base-ui-tooltip-trigger]") === el;
      pressed.current = acts(el, target) ? "acts" : own ? "explains" : null;
      next = pressed.current === "explains" ? !(now.current.open && (e as globalThis.PointerEvent).pointerType === "touch") : null;
    };
    const key = (e: Event) => void ((e as KeyboardEvent).key === "Enter" || (e as KeyboardEvent).key === " " ? press(e) : undefined);
    const click = () => void (next !== null && next !== now.current.open && now.current.change(next));
    const leave = (e: Event) => void ((e as globalThis.PointerEvent).pointerType !== "touch" && (pressed.current = null));
    const blur = (e: Event) => {
      const to = (e as globalThis.FocusEvent).relatedTarget;
      if (!(to instanceof Element && to.closest("[data-phone-layer]"))) leave(e);
    };
    const heard = { pointerdown: press, keydown: key, click, pointerleave: leave, focusout: blur };
    for (const [type, listener] of Object.entries(heard)) el.addEventListener(type, listener);
    return () => {
      for (const [type, listener] of Object.entries(heard)) el.removeEventListener(type, listener);
    };
  }, [trigger]);
  return pressed;
}

function HandOver({ store, props }: { store: TriggerPropsStore; props: TriggerProps }) {
  useLayoutEffect(() => store.set(props));
  useLayoutEffect(() => () => store.set(null), [store]);
  return null;
}
HandOver.displayName = "Tooltip.HandOver";

// Base UI marks a tooltip's trigger data-popup-open while the tooltip shows; controls style that as their own menu being
// open, so a hovered or focused button would turn to its pressed look half a second later.
export function mergeTriggerProps(given: TriggerProps, own: object): object {
  const { ref: _ref, "data-popup-open": _open, onFocus, ...props } = given as TriggerProps & { "data-popup-open"?: unknown | undefined };
  const focused = onFocus && { onFocus: (e: FocusEvent<Element>) => void (focusMoves() || onFocus(e)) };
  return mergeProps<"button">({ ...props, ...focused }, own);
}
