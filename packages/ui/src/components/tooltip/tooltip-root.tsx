import { useEffect, useLayoutEffect, useRef, useState, type FocusEvent, type ReactNode, type RefObject } from "react";
import { Tooltip as BaseTooltip } from "@base-ui/react/tooltip";
import { mergeProps } from "@base-ui/react/merge-props";
import { pageBoundary, usePortalContainer } from "../../utils/portal-context.js";
import { cn } from "../../utils/cn.js";
import { focusMoves } from "../../utils/move-focus.js";
import { observeResize } from "../../utils/observe-resize.js";
import { Kbd } from "../kbd/kbd.js";
import { KAESO_TOOLTIP_DEFAULT_VARIANTS, KAESO_TOOLTIP_VARIANTS, type TooltipProps } from "./tooltip.js";
import type { TriggerProps, TriggerPropsStore } from "./trigger-props.js";

// A tooltip is a dark island in both themes, so it never reads as another light control beside the one it names.
const popupClasses = "flex items-center gap-8 bg-tooltip text-small font-medium text-fg shadow-xs popup-motion away";

export function TooltipRoot({
  content,
  shortcut,
  triggerProps,
  here,
  side = KAESO_TOOLTIP_DEFAULT_VARIANTS.side,
  shape = KAESO_TOOLTIP_DEFAULT_VARIANTS.shape,
  open,
  defaultOpen,
  onOpenChange,
  disabled,
  delay,
  sideOffset = 8,
}: TooltipProps & { triggerProps: TriggerPropsStore; here: RefObject<Event | null> }) {
  const [met] = useState(() => cameBefore(here.current));
  // It leaves with the words it had, also where what it says changes back as it goes.
  const [last, setLast] = useState(content);
  if (open !== false && last !== content) setLast(content);
  const shown = open === false ? last : content;
  const pressed = usePressed(triggerProps);
  return (
    <BaseTooltip.Root
      {...(open !== undefined ? { open } : {})}
      defaultOpen={defaultOpen ?? met}
      onOpenChange={(o: boolean, details: BaseTooltip.Root.ChangeEventDetails) => {
        if (o && pressed.current) return details.cancel();
        onOpenChange?.(o);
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
          collisionPadding={8}
          className="z-70"
        >
          <TooltipPopup shape={shape}>
            <span>{shown}</span>
            {shortcut && <Kbd keys={shortcut} tone="plain" className="text-fg-tertiary" />}
          </TooltipPopup>
        </BaseTooltip.Positioner>
      </BaseTooltip.Portal>
    </BaseTooltip.Root>
  );
}
TooltipRoot.displayName = "Tooltip.Root";

/** Whether what came to the trigger before this code was there would have opened it: not a finger, nor a focus without its ring. */
function cameBefore(e: Event | null): boolean {
  if (e?.type.startsWith("focus")) return (e.target as Element).matches(":focus-visible");
  return !!e && (e as globalThis.PointerEvent).pointerType !== "touch";
}

/** Whether the trigger has been pressed since a person came to it. They know what it is by then: its tooltip stays away, also
    when a menu it opened gives the focus back, until the pointer or the focus has left it for something else. */
function usePressed(trigger: TriggerPropsStore) {
  const pressed = useRef(false);
  useEffect(() => {
    const el = trigger.element();
    if (!el) return;
    const press = () => void (pressed.current = true);
    const key = (e: Event) => void ((e as KeyboardEvent).key === "Enter" || (e as KeyboardEvent).key === " " ? press() : undefined);
    const leave = () => void (pressed.current = false);
    const blur = (e: Event) => {
      const to = (e as globalThis.FocusEvent).relatedTarget;
      if (!(to instanceof Element && to.closest("[data-phone-layer]"))) leave();
    };
    const heard = { pointerdown: press, keydown: key, pointerleave: leave, focusout: blur };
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

function TooltipPopup({ shape, children }: { shape: keyof typeof KAESO_TOOLTIP_VARIANTS.shape; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  const [wraps, setWraps] = useState(false);
  useLayoutEffect(() => {
    const el = ref.current;
    if (shape !== "pill" || wraps || !el) return;
    const check = () => {
      if (el.scrollWidth > el.clientWidth + 1) setWraps(true);
    };
    check();
    return observeResize([el], check);
  }, [shape, wraps]);
  return (
    <BaseTooltip.Popup
      ref={ref}
      role="tooltip"
      data-theme="dark"
      className={cn(popupClasses, KAESO_TOOLTIP_VARIANTS.shape[wraps ? "multiline" : shape].classes)}
      style={{ maxWidth: wraps || shape === "multiline" ? "min(var(--k-width-tooltip), var(--available-width))" : "var(--available-width)" }}
    >
      {children}
    </BaseTooltip.Popup>
  );
}
