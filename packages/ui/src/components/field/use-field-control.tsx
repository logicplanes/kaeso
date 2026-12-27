import { useId, type ReactNode } from "react";
import { useRowDescription } from "../../utils/row-description.js";
import { Field, useField, type KAESO_FIELD_VARIANTS } from "./field.js";

export interface FieldWrapProps {
  label?: ReactNode | undefined;
  description?: ReactNode | undefined;
  error?: ReactNode | undefined;
  optional?: boolean | undefined;
  required?: boolean | undefined;
  layout?: keyof typeof KAESO_FIELD_VARIANTS.layout | undefined;
}

/** What a control needs that stands in a `Field` or brings its own by its `label`, `description` or `error`. */
export function useFieldControl(
  props: FieldWrapProps & {
    invalid?: boolean | undefined;
    disabled?: boolean | undefined;
    disabledReason?: string | undefined;
    id?: string | undefined;
    className?: string | undefined;
  },
) {
  const field = useField();
  const row = useRowDescription();
  const auto = useId();
  const { label, error, optional, required, layout, invalid, className } = props;
  const disabled = props.disabled ?? (field?.disabled || undefined);
  // Off with a reason, a control says it under its label, or as a tooltip where it has none.
  const reason = disabled ? props.disabledReason : undefined;
  const description = props.description ?? (label ? reason : undefined);
  // It goes by what may be said, not by what is: a message that comes and goes must not take the control out of the page, with its focus, cursor and undo.
  const wraps = !field && (label !== undefined || description !== undefined || "description" in props || "error" in props);
  const controlId = props.id ?? `k-field-${auto}`;
  const describedBy = [row, description ? `${controlId}-description` : "", error ? `${controlId}-error` : ""].filter(Boolean).join(" ");
  const own = {
    ...(wraps ? { id: controlId } : {}),
    ...(describedBy ? { "aria-describedby": describedBy } : {}),
    ...(error || invalid ? { "aria-invalid": true } : {}),
    ...(wraps && required ? { "aria-required": true } : {}),
  };
  return {
    controlProps: (field ? field.controlProps : own) as Record<string, unknown>,
    wrapId: wraps ? controlId : undefined,
    disabled,
    reason,
    /** The class of the control itself: without one where the field around it takes it. */
    className: wraps ? undefined : className,
    wrap: (control: ReactNode) =>
      wraps ? (
        <Field {...{ label, description, error, invalid, optional, required, layout, disabled, className }} id={controlId}>
          {control}
        </Field>
      ) : (
        control
      ),
  };
}

/** @deprecated The next minor release removes it; `useFieldControl(props).wrap(control)` does the same and keeps the control where it is when an error comes. */
export function withField(
  props: FieldWrapProps & { id?: string | undefined; disabled?: boolean | undefined; invalid?: boolean | undefined; className?: string | undefined },
  control: ReactNode,
) {
  const { label, description, error } = props;
  if (label === undefined && description === undefined && error === undefined) return control;
  return <Field {...props}>{control}</Field>;
}
