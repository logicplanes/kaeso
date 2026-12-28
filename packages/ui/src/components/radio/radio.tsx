import { createContext, forwardRef, useContext, useId, type ReactNode } from "react";
import { Radio as BaseRadio } from "@base-ui/react/radio";
import { RadioGroup as BaseRadioGroup } from "@base-ui/react/radio-group";
import { cn } from "../../utils/cn.js";
import { useControllable } from "../../utils/use-controllable.js";
import { useField } from "../field/field.js";
import { GroupSurface } from "../settings/settings.js";
import { choiceRow } from "./choice-row.js";
import { labelled } from "./labelled.js";

export const KAESO_RADIO_VARIANTS = {
  variant: {
    default: { classes: "flex flex-col", description: "A list, each circle before its words (default)" },
    cards: {
      classes: "flex flex-col overflow-hidden rounded-group bg-raised shadow-xs",
      description: "Rows of one card with the circle at their end, for choices that need a sentence each",
    },
  },
} as const;
export const KAESO_RADIO_DEFAULT_VARIANTS = { variant: "default" } as const;

interface GroupState {
  variant: keyof typeof KAESO_RADIO_VARIANTS.variant;
  disabled: boolean;
  /** The whole group is off and says why, so the keyboard still reaches it. */
  soft: boolean;
  readOnly: boolean;
  chosen: string | undefined;
  /** The field's id, which the chosen option takes: a press on the field's label leads there. */
  chosenId: string | undefined;
}

const Ctx = createContext<GroupState>({ variant: "default", disabled: false, soft: false, readOnly: false, chosen: undefined, chosenId: undefined });

export interface RadioGroupProps {
  value?: string | undefined;
  defaultValue?: string | undefined;
  onValueChange?: ((value: string) => void) | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  readOnly?: boolean | undefined;
  name?: string | undefined;
  variant?: keyof typeof KAESO_RADIO_VARIANTS.variant | undefined;
  orientation?: "vertical" | "horizontal" | undefined;
  "aria-label"?: string | undefined;
  "aria-labelledby"?: string | undefined;
  className?: string | undefined;
  children: ReactNode;
}

const Group = forwardRef<HTMLDivElement, RadioGroupProps>(function RadioGroup(
  {
    value,
    defaultValue,
    onValueChange,
    disabled: disabledProp,
    disabledReason,
    readOnly = false,
    name,
    variant = "default",
    orientation = "vertical",
    className,
    children,
    ...props
  },
  ref,
) {
  const surface = useContext(GroupSurface);
  const field = useField();
  const reasonId = `k-radios-${useId()}-reason`;
  const [chosen, choose] = useControllable<string | undefined>(value, defaultValue, (next) => next !== undefined && onValueChange?.(next));
  const disabled = disabledProp ?? !!field?.disabled;
  const soft = disabled && !!disabledReason;
  const { id: chosenId, "aria-describedby": notes, ...state } = field?.controlProps ?? {};
  const describedBy = [notes, soft && reasonId].filter(Boolean).join(" ");
  const named = props["aria-label"] || props["aria-labelledby"];
  return (
    <Ctx.Provider value={{ variant, disabled, soft, readOnly, chosen, chosenId }}>
      <BaseRadioGroup
        ref={ref}
        value={chosen ?? null}
        onValueChange={(v: unknown) => choose(String(v))}
        {...(disabled && !soft ? { disabled } : {})}
        {...(soft ? { "aria-disabled": true } : {})}
        {...(readOnly || soft ? { readOnly: true } : {})}
        {...(name ? { name } : {})}
        {...(describedBy ? { "aria-describedby": describedBy } : {})}
        {...(!named && field?.labelId ? { "aria-labelledby": field.labelId } : {})}
        {...state}
        className={cn(
          variant === "cards" && surface ? "flex flex-col not-first:hairline-t" : KAESO_RADIO_VARIANTS.variant[variant].classes,
          orientation === "horizontal" && variant === "default" && "flex-row flex-wrap gap-x-24",
          className,
        )}
        {...props}
      >
        {children}
        {soft && (
          <p id={reasonId} className={cn("text-small text-pretty text-fg-secondary", variant === "cards" ? "px-20 py-10 hairline-t" : "basis-full py-6")}>
            {disabledReason}
          </p>
        )}
      </BaseRadioGroup>
    </Ctx.Provider>
  );
});
Group.displayName = "RadioGroup";

export interface RadioProps {
  value: string;
  label?: ReactNode | undefined;
  description?: ReactNode | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  id?: string | undefined;
  "aria-label"?: string | undefined;
  "aria-labelledby"?: string | undefined;
  "aria-describedby"?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

export const RadioCircle = forwardRef<HTMLButtonElement, RadioProps>(function RadioCircle(
  { value, disabled, id, className, "aria-label": ariaLabel, "aria-labelledby": labelledBy, "aria-describedby": describedBy, "data-force": force },
  ref,
) {
  const { soft } = useContext(Ctx);
  return (
    <BaseRadio.Root
      ref={ref}
      value={value}
      {...(soft ? { "aria-disabled": true } : disabled !== undefined ? { disabled } : {})}
      {...(id ? { id } : {})}
      {...(ariaLabel ? { "aria-label": ariaLabel } : {})}
      {...(labelledBy ? { "aria-labelledby": labelledBy } : {})}
      {...(describedBy ? { "aria-describedby": describedBy } : {})}
      {...(force ? { "data-force": force } : {})}
      data-choice=""
      className={cn(
        "relative -m-3 inline-flex size-24 shrink-0 cursor-pointer items-center justify-center rounded-pill outline-none tap-target disabled:cursor-not-allowed",
        className,
      )}
    >
      <span aria-hidden data-shape="dot" className="size-18 rounded-pill choice-mark" />
    </BaseRadio.Root>
  );
});
RadioCircle.displayName = "RadioCircle";

const Root = forwardRef<HTMLButtonElement, RadioProps>(function Radio(
  { label, description, disabledReason, id, className, disabled: disabledProp, ...props },
  ref,
) {
  const group = useContext(Ctx);
  const auto = `k-radio-${useId()}`;
  const rid = id ?? (group.chosen === props.value ? group.chosenId : undefined) ?? auto;
  const disabled = !!disabledProp || group.disabled;
  const reason = disabledProp ? disabledReason : undefined;
  const circle = { ref, id: rid, ...(disabledProp !== undefined ? { disabled: disabledProp } : {}), ...props };
  if (!label) return <RadioCircle className={className} {...circle} />;
  // Not from the field's id: its own description and error are named after that.
  const named = labelled(id ?? auto, label, description ?? reason, props);
  return choiceRow({
    card: group.variant === "cards",
    id: rid,
    disabled,
    readOnly: group.readOnly,
    force: props["data-force"],
    named,
    label,
    description,
    reason,
    className,
    mark: <RadioCircle {...circle} {...named.aria} />,
  });
});
Root.displayName = "Radio";

export const Radio = Root;
export const RadioGroup = Group;
