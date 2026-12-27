import { forwardRef, useId, type CSSProperties, type ReactNode } from "react";
import { Switch as BaseSwitch } from "@base-ui/react/switch";
import { cn } from "../../utils/cn.js";
import { useRowDescription } from "../../utils/row-description.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { Spinner, useDelayedLoading } from "../loader/loader.js";
import { labelled } from "../radio/labelled.js";
import { useField } from "../field/field.js";
import { COMPACT_ROW_CONTROL } from "../../utils/row-control.js";

export const KAESO_SWITCH_VARIANTS = {
  size: {
    sm: { classes: "h-16 w-28 p-3", description: "28×16, 10px thumb: in a bar or a table's row" },
    md: { classes: "h-20 w-36 p-3", description: "36×20, 14px thumb (default)" },
    lg: { classes: "h-24 w-44 p-3", description: "44×24, 18px thumb: for older code only" },
  },
} as const;
export const KAESO_SWITCH_DEFAULT_VARIANTS = { size: "md" } as const;

const THUMB = { sm: "size-10", md: "size-14", lg: "size-18" } as const;

// How far an on thumb moves: the track's inner width less the thumb. choice-thumb reads it, never Tailwind's translate-x.
const TRAVEL = {
  sm: { "--k-thumb-travel": "12px" },
  md: { "--k-thumb-travel": "16px" },
  lg: { "--k-thumb-travel": "20px" },
} as Record<keyof typeof THUMB, CSSProperties>;

const BUSY = {
  sm: "size-10 inset-y-3 end-3 group-data-checked/sw:end-auto group-data-checked/sw:start-3",
  md: "size-12 inset-y-4 end-4 group-data-checked/sw:end-auto group-data-checked/sw:start-4",
  lg: "size-16 inset-y-4 end-4 group-data-checked/sw:end-auto group-data-checked/sw:start-4",
} as const;

// The same place while a state is being saved, by where the thumb went.
const SAVING = {
  sm: { on: "size-10 inset-y-3 start-3", off: "size-10 inset-y-3 end-3" },
  md: { on: "size-12 inset-y-4 start-4", off: "size-12 inset-y-4 end-4" },
  lg: { on: "size-16 inset-y-4 start-4", off: "size-16 inset-y-4 end-4" },
} as const;

export interface SwitchProps {
  checked?: boolean | undefined;
  defaultChecked?: boolean | undefined;
  onCheckedChange?: ((checked: boolean) => void) | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  readOnly?: boolean | undefined;
  loading?: boolean | undefined;
  saving?: boolean | undefined;
  name?: string | undefined;
  size?: keyof typeof KAESO_SWITCH_VARIANTS.size | undefined;
  label?: ReactNode | undefined;
  description?: ReactNode | undefined;
  error?: ReactNode | undefined;
  id?: string | undefined;
  "aria-label"?: string | undefined;
  "aria-labelledby"?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

const SwitchControl = forwardRef<HTMLButtonElement, SwitchProps>(function Switch(
  {
    checked,
    defaultChecked,
    onCheckedChange,
    disabled: disabledProp,
    disabledReason,
    readOnly,
    loading,
    saving,
    name,
    size = "md",
    label,
    description,
    error,
    id,
    className,
    "data-force": force,
    ...aria
  },
  ref,
) {
  const auto = useId();
  const field = useField();
  // A lone switch in a Field is named by the field's label; one with a name of its own only takes its state and its notes.
  const lone = field && !label && !aria["aria-label"] && !aria["aria-labelledby"];
  const sid = id ?? (lone ? field.controlId : `k-switch-${auto}`);
  const disabled = disabledProp ?? (field?.disabled || undefined);
  const soft = !!disabledReason && !!disabled;
  const going = saving === undefined ? undefined : saving ? "on" : "off";
  const busy = !!loading || !!going;
  const rowDescription = useRowDescription();
  const spinning = useDelayedLoading(busy);
  const reason = soft && label ? disabledReason : undefined;
  const notes = label ? (description ?? reason ?? error) : undefined;
  const named = labelled(sid, label, notes, {
    ...aria,
    ...(field?.controlProps["aria-describedby"] ? { "aria-describedby": field.controlProps["aria-describedby"] } : {}),
  });
  const cursor = disabled ? "cursor-not-allowed" : readOnly ? "cursor-default" : "cursor-pointer";
  const switchEl = (
    <BaseSwitch.Root
      ref={ref}
      id={sid}
      {...(checked !== undefined ? { checked } : {})}
      {...(defaultChecked !== undefined ? { defaultChecked } : {})}
      {...(onCheckedChange ? { onCheckedChange: (c: boolean) => onCheckedChange(c) } : {})}
      {...(disabled !== undefined && !soft ? { disabled } : {})}
      {...(readOnly || busy || soft ? { readOnly: true } : {})}
      {...(soft ? { "aria-disabled": true } : {})}
      {...(name ? { name } : {})}
      {...(busy ? { "aria-busy": true } : {})}
      {...(going ? { "data-saving": going } : {})}
      {...(force ? { "data-force": force } : {})}
      {...(error || field?.invalid ? { "aria-invalid": true } : {})}
      {...(lone && field.labelId ? { "aria-labelledby": field.labelId } : {})}
      {...aria}
      {...named.aria}
      {...(rowDescription && !named.aria["aria-describedby"] ? { "aria-describedby": rowDescription } : {})}
      data-choice=""
      className={cn(
        "group/sw relative inline-flex shrink-0 items-center rounded-pill choice-track focus-ring tap-target",
        cursor,
        KAESO_SWITCH_VARIANTS.size[size].classes,
        !label && className,
      )}
    >
      <BaseSwitch.Thumb className={cn("block rounded-pill choice-thumb", THUMB[size])} style={TRAVEL[size]} />
      {spinning && (
        <Spinner aria-hidden className={cn("absolute text-fg-secondary", going ? SAVING[size][going] : ["group-data-checked/sw:text-on-ink", BUSY[size]])} />
      )}
    </BaseSwitch.Root>
  );
  // The Tooltip stays mounted when it has nothing to say: unwrapping would remount the switch and drop its focus.
  const control = (
    <Tooltip content={soft ? disabledReason : ""} disabled={!soft}>
      {switchEl}
    </Tooltip>
  );
  if (!label) return control;
  return (
    <label htmlFor={sid} data-choice-row="" className={cn("flex min-h-32 items-center justify-between gap-16 select-none coarse:min-h-44", cursor, className)}>
      <span className="flex min-w-0 flex-col wrap-anywhere">
        <span id={named.labelId} className={cn("text-body", disabled ? "text-fg-tertiary" : "text-fg")}>
          {label}
        </span>
        {notes && (
          <span id={named.descriptionId} className="flex flex-col text-small text-pretty">
            {description && <span className={disabled ? "text-fg-tertiary" : "text-fg-secondary"}>{description}</span>}
            {reason && <span className="text-fg-secondary">{reason}</span>}
            {error && <span className="text-danger-text">{error}</span>}
          </span>
        )}
      </span>
      {control}
    </label>
  );
});
SwitchControl.displayName = "Switch";

export const Switch = Object.assign(SwitchControl, { [COMPACT_ROW_CONTROL]: true as const });
