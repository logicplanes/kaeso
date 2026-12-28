import { forwardRef, Fragment, useId, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { useControllable } from "../../utils/use-controllable.js";
import { useField } from "../field/field.js";
import { KAESO_RADIO_VARIANTS, Radio, RadioGroup } from "../radio/radio.js";
import { Select } from "../select/select.js";
import { useUiText } from "../../i18n/context.js";

export const KAESO_ROLE_PICKER_VARIANTS = {
  appearance: {
    list: {
      classes: KAESO_RADIO_VARIANTS.variant.cards.classes,
      description: "Every role as a row of one card, built-in then custom (default): where the role is the question",
    },
    select: { classes: "", description: "A field that opens the roles: forms, table rows and filters" },
  },
} as const;
export const KAESO_ROLE_PICKER_DEFAULT_VARIANTS = { appearance: "list" } as const;

export interface RoleOption {
  value: string;
  label: string;
  description?: string | undefined;
  custom?: boolean | undefined;
  /** An answer that is no role, such as “Every role” or “Invite only”: it stands before them, under no caption. */
  apart?: boolean | undefined;
  hint?: string | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  "data-force"?: string | undefined;
}

export interface RolePickerProps {
  roles: RoleOption[];
  value?: string | null | undefined;
  defaultValue?: string | undefined;
  onValueChange?: ((value: string) => void) | undefined;
  appearance?: keyof typeof KAESO_ROLE_PICKER_VARIANTS.appearance | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  readOnly?: boolean | undefined;
  name?: string | undefined;
  label?: string | undefined;
  description?: ReactNode | undefined;
  withDescription?: boolean | undefined;
  "aria-label"?: string | undefined;
  fullWidth?: boolean | undefined;
  size?: "sm" | "md" | undefined;
  className?: string | undefined;
}

export const RolePicker = forwardRef<HTMLDivElement, RolePickerProps>(function RolePicker(
  {
    roles,
    value,
    defaultValue,
    onValueChange,
    appearance = "list",
    label,
    description,
    withDescription = false,
    "aria-label": ariaLabel,
    fullWidth,
    size = "md",
    className,
    ...state
  },
  ref,
) {
  const t = useUiText();
  const id = useId();
  const field = useField();
  const [chosen, choose] = useControllable<string | null>(value, defaultValue ?? null, (next) => next !== null && onValueChange?.(next));
  const hasCustom = roles.some((r) => r.custom);
  const sections = [
    { caption: undefined, items: roles.filter((r) => r.apart) },
    { caption: hasCustom ? t("rolePicker.builtInRoles", "Built-in roles") : undefined, items: roles.filter((r) => !r.apart && !r.custom) },
    { caption: t("rolePicker.customRoles", "Custom roles"), items: roles.filter((r) => !r.apart && r.custom) },
  ].filter((s) => s.items.length > 0);
  const named = ariaLabel ?? (label || field?.labelId ? undefined : t("rolePicker.role", "Role"));
  if (appearance === "select") {
    const notes = [
      withDescription && roles.find((r) => r.value === chosen)?.description,
      description,
      // With a note of its own the field would leave the reason out.
      label && state.disabled && state.disabledReason,
    ].filter(Boolean);
    return (
      <div ref={ref} className={cn("min-w-0", fullWidth && "w-full", className)}>
        <Select
          {...state}
          {...(label ? { label } : {})}
          {...(named ? { "aria-label": named } : {})}
          {...(withDescription || description !== undefined ? { description: notes.length ? <Lines of={notes} /> : undefined } : {})}
          fullWidth={fullWidth}
          size={size}
          value={chosen}
          onValueChange={choose}
          options={sections.flatMap(({ caption, items }) =>
            items.map((r) => {
              const reason = r.disabled && r.disabledReason;
              return {
                value: r.value,
                label: r.label,
                textValue: r.label,
                group: caption,
                disabled: r.disabled,
                description:
                  r.description && reason ? (
                    <Lines
                      of={[
                        <span key="is" className="text-fg-tertiary">
                          {r.description}
                        </span>,
                        reason,
                      ]}
                    />
                  ) : (
                    reason || r.description
                  ),
              };
            }),
          )}
        />
      </div>
    );
  }
  const off = state.disabled ?? field?.disabled;
  return (
    <RadioGroup ref={ref} variant="cards" {...state} value={chosen ?? ""} onValueChange={choose} aria-label={named ?? label} className={className}>
      {sections.map(({ caption, items }, i) => {
        const rows = items.map((r, k) => (
          <Radio
            key={r.value}
            value={r.value}
            // The hint stands on the name's line and isn't part of the name.
            {...(r.hint ? { "aria-labelledby": `${id}-${i}-${k}`, "aria-describedby": `${id}-${i}-${k}-hint` } : {})}
            label={
              r.hint ? (
                <>
                  <span id={`${id}-${i}-${k}`} className="me-8">
                    {r.label}
                  </span>
                  <span id={`${id}-${i}-${k}-hint`} className={cn("text-small font-regular", !(off || r.disabled) && "text-fg-secondary", figures(r.hint))}>
                    {r.hint}
                  </span>
                </>
              ) : (
                r.label
              )
            }
            description={r.description}
            disabled={r.disabled}
            disabledReason={r.disabledReason}
            data-force={r["data-force"]}
          />
        ));
        if (!caption) return <Fragment key="plain">{rows}</Fragment>;
        return (
          <div key={caption} role="group" aria-labelledby={`${id}-${i}`} className="flex flex-col not-first:hairline-t">
            <span id={`${id}-${i}`} className="px-20 pt-12 pb-4 text-caption font-medium text-fg-secondary">
              {caption}
            </span>
            <div className="flex flex-col">{rows}</div>
          </div>
        );
      })}
    </RadioGroup>
  );
});
RolePicker.displayName = "RolePicker";

const Lines = ({ of }: { of: ReactNode[] }) =>
  of.map((line, i) => (
    <span key={i} className="block">
      {line}
    </span>
  ));
