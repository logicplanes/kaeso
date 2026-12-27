import { forwardRef, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { RadioGroup as BaseRadioGroup } from "@base-ui/react/radio-group";
import { Radio as BaseRadio } from "@base-ui/react/radio";
import { cn } from "../../utils/cn.js";
import { observeResize } from "../../utils/observe-resize.js";
import { useControllable } from "../../utils/use-controllable.js";
import { useIndicator } from "../../hooks/use-indicator.js";
import { useScrollFadeX } from "../../hooks/use-scroll-fade.js";
import { useField } from "../field/field.js";
import { Icon, type IconData } from "../icon/icon.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { useRaised } from "../../utils/inset.js";

export const KAESO_SEGMENTED_VARIANTS = {
  size: {
    sm: { classes: "h-32 p-2 gap-2", description: "32px track, 28px items: toolbars and popovers" },
    md: { classes: "h-36 p-2 gap-2", description: "36px track, 32px items (default)" },
  },
} as const;
export const KAESO_SEGMENTED_DEFAULT_VARIANTS = { size: "md" } as const;

const ITEM = { sm: "h-28 px-10 text-body", md: "h-32 px-12 text-body" } as const;
const ITEM_ICON = { sm: "w-28 px-0 coarse:w-44", md: "w-32 px-0 coarse:w-44" } as const;
const ITEM_LEADING_ICON = { sm: "pl-8", md: "pl-10" } as const;

export interface SegmentedOption {
  value: string;
  label?: ReactNode | undefined;
  icon?: IconData | undefined;
  "aria-label"?: string | undefined;
  disabled?: boolean | undefined;
  "data-force"?: string | undefined;
}

export interface SegmentedProps {
  options: SegmentedOption[];
  value?: string | undefined;
  defaultValue?: string | undefined;
  onValueChange?: ((value: string) => void) | undefined;
  size?: keyof typeof KAESO_SEGMENTED_VARIANTS.size | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  readOnly?: boolean | undefined;
  fullWidth?: boolean | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

export const Segmented = forwardRef<HTMLDivElement, SegmentedProps>(function Segmented(
  {
    options,
    value,
    defaultValue,
    onValueChange,
    size = "md",
    disabled: disabledProp,
    disabledReason,
    readOnly,
    fullWidth,
    className,
    "aria-label": ariaLabel,
    "data-force": force,
  },
  ref,
) {
  const [current, setCurrent] = useControllable(value, defaultValue ?? options[0]?.value ?? "", onValueChange);
  const track = useRef<HTMLDivElement | null>(null);
  const ind = useIndicator(track, "[data-checked]", `${current}|${options.length}|${size}`);
  const raised = useRaised();
  const field = useField();
  const disabled = disabledProp || field?.disabled;
  const soft = !!disabledReason && !!disabled;
  const reading = readOnly && !disabled;
  const [overflowing, setOverflowing] = useState(false);
  const values = options.map((o) => o.value).join("|");
  useLayoutEffect(() => {
    const el = track.current;
    if (!el) return;
    const items = [...el.querySelectorAll<HTMLElement>('[role="radio"]')];
    // Measured from the segments, not scrollWidth: their tap targets reach past the track on a touch screen.
    const measure = () => setOverflowing(items.some((i) => i.offsetLeft + i.offsetWidth > el.clientWidth));
    measure();
    return observeResize([el, ...items], measure);
  }, [values, size]);
  useScrollFadeX(track, '[role="radio"]', values);
  useLayoutEffect(() => {
    const el = track.current;
    const item = el?.querySelector<HTMLElement>("[data-checked]");
    if (!overflowing || !el || !item) return;
    const pad = parseFloat(getComputedStyle(el).scrollPaddingInlineStart) || 0;
    if (item.offsetLeft - pad < el.scrollLeft) el.scrollLeft = item.offsetLeft - pad;
    else if (item.offsetLeft + item.offsetWidth + pad > el.scrollLeft + el.clientWidth)
      el.scrollLeft = item.offsetLeft + item.offsetWidth + pad - el.clientWidth;
  }, [current, overflowing]);
  const control = (
    <BaseRadioGroup
      ref={(el: HTMLDivElement | null) => {
        track.current = el;
        if (typeof ref === "function") ref(el);
        else if (ref) ref.current = el;
      }}
      value={current}
      onValueChange={(v: unknown) => setCurrent(String(v))}
      {...(disabled && !soft ? { disabled } : {})}
      {...(readOnly || soft ? { readOnly: true } : {})}
      {...(soft ? { "aria-disabled": true } : {})}
      {...(ariaLabel ? { "aria-label": ariaLabel } : field?.labelId ? { "aria-labelledby": field.labelId } : {})}
      {...(field?.controlProps["aria-describedby"] ? { "aria-describedby": field.controlProps["aria-describedby"] } : {})}
      {...(field?.invalid ? { "aria-invalid": true } : {})}
      {...(force ? { "data-force": force } : {})}
      className={cn(
        "relative isolate inline-flex max-w-full items-center rounded-pill",
        overflowing && "scroll-px-40 overflow-x-auto overflow-y-hidden overscroll-x-contain scrollbar-none scroll-fade-x",
        raised && !reading ? "bg-fill-2" : "bg-fill-1",
        field?.invalid ? "ring-invalid" : reading && "shadow-ring",
        KAESO_SEGMENTED_VARIANTS.size[size].classes,
        overflowing && "coarse:h-44",
        fullWidth ? "flex w-full" : "w-fit",
        className,
      )}
    >
      <span
        aria-hidden
        className={cn(
          "absolute top-0 left-0 -z-10 rounded-pill",
          reading ? "bg-fill-2" : "segment-indicator-raised",
          reading || disabled ? "forced-colors:outline" : "shadow-segment",
          ind.animate && "indicator-motion",
          !ind.ready && "opacity-0",
        )}
        style={{ transform: `translate(${ind.x}px, ${ind.y}px)`, width: ind.w, height: ind.h }}
      />
      {options.map((o) => {
        const iconOnly = o.icon && !o.label;
        const chosen = o.value === current;
        // A press on the field's label goes to the chosen segment, which would otherwise take that label as its name.
        const labelled = field?.labelId && chosen;
        const nameId = labelled && !iconOnly ? `${field.controlId}-chosen` : undefined;
        const item = (
          <BaseRadio.Root
            key={o.value}
            value={o.value}
            {...(o.disabled ? { disabled: true } : {})}
            {...(o["data-force"] ? { "data-force": o["data-force"] } : {})}
            {...(iconOnly && o["aria-label"] ? { "aria-label": o["aria-label"] } : {})}
            {...(labelled ? { id: field.controlId } : {})}
            {...(nameId ? { "aria-labelledby": nameId } : {})}
            className={cn(
              "relative inline-flex cursor-pointer items-center justify-center gap-6 rounded-pill font-medium whitespace-nowrap transition-control focus-ring-segment tap-target",
              chosen ? "text-fg" : "text-fg-secondary",
              !chosen && !reading && !disabled && ["hover:text-fg", raised ? "active:bg-fill-3" : "active:bg-fill-2"],
              reading && "cursor-default",
              disabled ? ["cursor-not-allowed", chosen ? "text-fg-tertiary" : "text-fg-disabled"] : "disabled:cursor-not-allowed disabled:text-fg-disabled",
              ITEM[size],
              iconOnly && ITEM_ICON[size],
              o.icon && o.label && ITEM_LEADING_ICON[size],
              fullWidth && "flex-1",
            )}
          >
            {o.icon && <Icon icon={o.icon} size="sm" />}
            {nameId ? <span id={nameId}>{o.label}</span> : o.label}
          </BaseRadio.Root>
        );
        return iconOnly && o["aria-label"] ? (
          <Tooltip key={o.value} content={o["aria-label"]}>
            {item}
          </Tooltip>
        ) : (
          item
        );
      })}
    </BaseRadioGroup>
  );
  if (disabledReason === undefined) return control;
  return (
    <Tooltip content={soft ? disabledReason : ""} disabled={!soft}>
      {control}
    </Tooltip>
  );
});
Segmented.displayName = "Segmented";
