import { useLayoutEffect, useRef, useState, type FocusEvent, type ReactNode } from "react";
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
  side = KAESO_TOOLTIP_DEFAULT_VARIANTS.side,
  shape = KAESO_TOOLTIP_DEFAULT_VARIANTS.shape,
  open,
  defaultOpen,
  onOpenChange,
  disabled,
  delay,
  sideOffset = 8,
}: TooltipProps & { triggerProps: TriggerPropsStore }) {
  // It leaves with the words it had, also where what it says changes back as it goes.
  const [last, setLast] = useState(content);
  if (open !== false && last !== content) setLast(content);
  const shown = open === false ? last : content;
  return (
    <BaseTooltip.Root
      {...(open !== undefined ? { open } : {})}
      {...(defaultOpen !== undefined ? { defaultOpen } : {})}
      {...(onOpenChange ? { onOpenChange: (o: boolean) => onOpenChange(o) } : {})}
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
  // Focus that comes back from a menu or a dialog as it closes asks for nothing.
  const returns = (e: FocusEvent<Element>) => {
    const layer = e.relatedTarget?.closest("[data-phone-layer], [role=menu], [role=listbox]");
    return !!layer && !layer.contains(e.currentTarget);
  };
  const focused = onFocus && { onFocus: (e: FocusEvent<Element>) => void (focusMoves() || returns(e) || onFocus(e)) };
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
