import { createContext, forwardRef, useContext, useId, type ReactNode } from "react";
import { Checkbox as BaseCheckbox } from "@base-ui/react/checkbox";
import { CheckboxGroup as BaseCheckboxGroup } from "@base-ui/react/checkbox-group";
import { cn } from "../../utils/cn.js";
import { choiceRow, choices, choicesReason, PLATE } from "../radio/choice-row.js";
import { labelled } from "../radio/labelled.js";
import { useField } from "../field/field.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { useGroupSurface } from "../../utils/inset.js";

export const KAESO_CHECKBOX_VARIANTS = {
  size: {
    md: { classes: "size-18 rounded-checkbox", description: "18px, radius 4 (default)" },
  },
  variant: {
    default: { classes: "", description: "The box with its label beside it (default)" },
    card: {
      classes: PLATE,
      description: "A row of a settings group, or a card of its own, with the box at the end, for an option with a description",
    },
  },
} as const;
export const KAESO_CHECKBOX_DEFAULT_VARIANTS = { size: "md", variant: "default" } as const;

export interface CheckboxProps {
  checked?: boolean | undefined;
  defaultChecked?: boolean | undefined;
  onCheckedChange?: ((checked: boolean) => void) | undefined;
  indeterminate?: boolean | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  readOnly?: boolean | undefined;
  required?: boolean | undefined;
  invalid?: boolean | undefined;
  name?: string | undefined;
  value?: string | undefined;
  label?: ReactNode | undefined;
  description?: ReactNode | undefined;
  parent?: boolean | undefined;
  variant?: keyof typeof KAESO_CHECKBOX_VARIANTS.variant | undefined;
  id?: string | undefined;
  "aria-label"?: string | undefined;
  "aria-describedby"?: string | undefined;
  "aria-labelledby"?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

interface GroupState {
  cards: boolean;
  disabled: boolean;
  /** The whole group is off and says why, so the keyboard still reaches its boxes. */
  soft: boolean;
  readOnly: boolean;
  invalid: boolean;
}

const Ctx = createContext<GroupState | null>(null);

export const CheckboxBox = forwardRef<HTMLButtonElement, CheckboxProps>(function CheckboxBox(
  {
    checked,
    defaultChecked,
    onCheckedChange,
    indeterminate,
    disabled,
    disabledReason,
    readOnly,
    required,
    invalid,
    name,
    value,
    id,
    className,
    parent,
    "aria-label": ariaLabel,
    "aria-describedby": describedBy,
    "aria-labelledby": labelledBy,
    "data-force": force,
    ...rest
  },
  ref,
) {
  const group = useContext(Ctx);
  const soft = !!group?.soft || (!!disabled && !!disabledReason);
  return (
    <BaseCheckbox.Root
      ref={ref}
      {...rest}
      {...(checked !== undefined ? { checked } : {})}
      {...(defaultChecked !== undefined ? { defaultChecked } : {})}
      {...(onCheckedChange ? { onCheckedChange: (c: boolean) => onCheckedChange(c) } : {})}
      {...(indeterminate !== undefined ? { indeterminate } : {})}
      {...(soft ? { "aria-disabled": true } : disabled !== undefined ? { disabled } : {})}
      {...(readOnly || group?.readOnly || soft ? { readOnly: true } : {})}
      {...(required !== undefined ? { required } : {})}
      {...(name ? { name } : {})}
      {...(value ? { value } : {})}
      {...(id ? { id } : {})}
      {...(parent ? { parent } : {})}
      {...(ariaLabel ? { "aria-label": ariaLabel } : {})}
      {...(describedBy ? { "aria-describedby": describedBy } : {})}
      {...(labelledBy ? { "aria-labelledby": labelledBy } : {})}
      {...((invalid ?? group?.invalid) ? { "aria-invalid": true } : {})}
      {...(force ? { "data-force": force } : {})}
      data-choice=""
      className={cn(
        "group/cb relative -m-3 inline-flex size-24 shrink-0 cursor-pointer items-center justify-center rounded-checkbox outline-none tap-target disabled:cursor-not-allowed",
        className,
      )}
    >
      <span aria-hidden className={cn("flex items-center justify-center choice-mark", KAESO_CHECKBOX_VARIANTS.size.md.classes)}>
        <BaseCheckbox.Indicator keepMounted className="flex items-center justify-center">
          <svg viewBox="0 0 12 12" className="size-12" fill="none" aria-hidden>
            <path
              d="M2.5 6.25 4.9 8.5 9.5 3.75"
              stroke="currentColor"
              strokeWidth="1.75"
              strokeLinecap="round"
              strokeLinejoin="round"
              pathLength={1}
              className="check-draw"
            />
            <path d="M3 6h6" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" className="hidden group-data-indeterminate/cb:block" />
          </svg>
        </BaseCheckbox.Indicator>
      </span>
    </BaseCheckbox.Root>
  );
});
CheckboxBox.displayName = "CheckboxBox";

const Root = forwardRef<HTMLButtonElement, CheckboxProps>(function Checkbox(
  { label, description, disabled: disabledProp, disabledReason, id, className, variant, ...own },
  ref,
) {
  const auto = useId();
  const group = useContext(Ctx);
  const surface = useGroupSurface();
  // In a group the field belongs to the group, which its label names and its notes describe.
  const field = useField();
  const lone = group ? null : field;
  const named = label || own["aria-label"] || own["aria-labelledby"];
  const boxId = id ?? (lone && !named ? lone.controlId : `k-cb-${auto}`);
  const off = group?.disabled || (disabledProp ?? !!lone?.disabled);
  const reason = disabledProp ? disabledReason : undefined;
  const describedBy = [own["aria-describedby"], lone?.controlProps["aria-describedby"]].filter(Boolean).join(" ");
  const box = {
    ...own,
    ref,
    id: boxId,
    disabled: off,
    invalid: own.invalid ?? lone?.invalid,
    ...(describedBy ? { "aria-describedby": describedBy } : {}),
    ...(!named && lone?.labelId ? { "aria-labelledby": lone.labelId } : {}),
  };
  // The Tooltip stays when it has nothing to say: unwrapping would draw the box anew and drop its focus.
  if (!label)
    return (
      <Tooltip content={reason ?? ""} disabled={!reason}>
        <CheckboxBox {...box} disabledReason={reason} className={className} />
      </Tooltip>
    );
  const words = labelled(boxId, label, description ?? reason, box);
  const card = variant ? variant === "card" : !!group?.cards;
  return choiceRow({
    kind: !card ? "line" : group?.cards || surface ? "row" : "plate",
    lone: !group,
    id: boxId,
    disabled: off,
    readOnly: own.readOnly || group?.readOnly,
    force: own["data-force"],
    named: words,
    label,
    description,
    reason,
    className,
    mark: <CheckboxBox {...box} {...words.aria} disabledReason={reason} />,
  });
});
Root.displayName = "Checkbox";

export const KAESO_CHECKBOX_GROUP_VARIANTS = {
  variant: {
    default: { classes: "flex flex-col", description: "A list of checkboxes (default)" },
    cards: {
      classes: `flex flex-col overflow-hidden ${PLATE}`,
      description: "Rows inside a settings group with the box at the end, for options with descriptions",
    },
  },
} as const;
export const KAESO_CHECKBOX_GROUP_DEFAULT_VARIANTS = { variant: "default" } as const;

export interface CheckboxGroupProps {
  value?: string[] | undefined;
  defaultValue?: string[] | undefined;
  onValueChange?: ((value: string[]) => void) | undefined;
  allValues?: string[] | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  readOnly?: boolean | undefined;
  variant?: keyof typeof KAESO_CHECKBOX_GROUP_VARIANTS.variant | undefined;
  "aria-label"?: string | undefined;
  "aria-labelledby"?: string | undefined;
  className?: string | undefined;
  children: ReactNode;
}

const Group = forwardRef<HTMLDivElement, CheckboxGroupProps>(function CheckboxGroup(
  {
    value,
    defaultValue,
    onValueChange,
    allValues,
    disabled: disabledProp,
    disabledReason,
    readOnly = false,
    variant = "default",
    className,
    children,
    ...props
  },
  ref,
) {
  const surface = useGroupSurface();
  const field = useField();
  const reasonId = `k-boxes-${useId()}-reason`;
  const cards = variant === "cards";
  const disabled = disabledProp ?? !!field?.disabled;
  const soft = disabled && !!disabledReason;
  const describedBy = [field?.controlProps["aria-describedby"], soft && reasonId].filter(Boolean).join(" ");
  const named = props["aria-label"] || props["aria-labelledby"];
  return (
    <Ctx.Provider value={{ cards, disabled, soft, readOnly, invalid: !!field?.invalid }}>
      <BaseCheckboxGroup
        ref={ref}
        {...(value !== undefined ? { value } : {})}
        {...(defaultValue !== undefined ? { defaultValue } : {})}
        {...(onValueChange ? { onValueChange: (v: string[]) => onValueChange(v) } : {})}
        {...(allValues ? { allValues } : {})}
        {...(soft ? { "aria-disabled": true } : { disabled })}
        {...(describedBy ? { "aria-describedby": describedBy } : {})}
        {...(!named && field?.labelId ? { "aria-labelledby": field.labelId } : {})}
        className={cn(choices(cards, surface, KAESO_CHECKBOX_GROUP_VARIANTS.variant[variant].classes), className)}
        {...props}
      >
        {children}
        {soft && choicesReason(reasonId, cards, disabledReason)}
      </BaseCheckboxGroup>
    </Ctx.Provider>
  );
});
Group.displayName = "CheckboxGroup";

export const Checkbox = Root;
export const CheckboxGroup = Group;
