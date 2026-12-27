import {
  createContext,
  forwardRef,
  useContext,
  useEffect,
  useId,
  useMemo,
  useRef,
  type FieldsetHTMLAttributes,
  type HTMLAttributes,
  type ReactNode,
} from "react";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { focusRefused, watchPresses } from "../../utils/focus-refused.js";
import { Label } from "../label/label.js";
import { useRowDescription } from "../../utils/row-description.js";

export const KAESO_FIELD_VARIANTS = {
  layout: {
    vertical: { classes: "flex min-w-0 flex-col gap-6", description: "Label above the control (default)" },
    horizontal: {
      classes: "flex min-w-0 flex-wrap items-baseline gap-x-24 gap-y-6",
      description: "Label in a column on the left, where there is room beside it",
    },
  },
} as const;
export const KAESO_FIELD_DEFAULT_VARIANTS = { layout: "vertical" } as const;

export interface FieldContextValue {
  controlId: string;
  labelId: string | undefined;
  descriptionId: string | undefined;
  errorId: string | undefined;
  invalid: boolean;
  disabled: boolean;
  required: boolean;
  controlProps: { id: string; "aria-describedby"?: string | undefined; "aria-invalid"?: true | undefined; "aria-required"?: true | undefined };
}

const FieldContext = createContext<FieldContextValue | null>(null);
export const useField = () => useContext(FieldContext);

export interface FieldProps extends Omit<HTMLAttributes<HTMLDivElement>, "children"> {
  label?: ReactNode | undefined;
  description?: ReactNode | undefined;
  invalid?: boolean | undefined;
  error?: ReactNode | undefined;
  optional?: boolean | undefined;
  required?: boolean | undefined;
  disabled?: boolean | undefined;
  layout?: keyof typeof KAESO_FIELD_VARIANTS.layout | undefined;
  id?: string | undefined;
  children: ReactNode;
}

export const Field = forwardRef<HTMLDivElement, FieldProps>(function Field(
  { label, description, invalid: invalidProp, error, optional, required = false, disabled = false, layout = "vertical", id, className, children, ...props },
  ref,
) {
  const auto = useId();
  const row = useRowDescription();
  const controlId = id ?? `k-field-${auto}`;
  const labelId = label ? `${controlId}-label` : undefined;
  const descriptionId = description ? `${controlId}-description` : undefined;
  const errorId = error ? `${controlId}-error` : undefined;
  const invalid = !!invalidProp || !!error;
  const root = useRef<HTMLDivElement>(null);
  const refs = useMemo(() => mergeRefs(root, ref), [ref]);
  const said = useRef(!!error);
  useEffect(watchPresses, []);
  useEffect(() => {
    if (error && !said.current && root.current) focusRefused(root.current, controlId);
    said.current = !!error;
  }, [error, controlId]);
  const describedBy = [row, descriptionId, errorId].filter(Boolean).join(" ") || undefined;
  const value: FieldContextValue = {
    controlId,
    labelId,
    descriptionId,
    errorId,
    invalid,
    disabled,
    required,
    controlProps: {
      id: controlId,
      ...(describedBy ? { "aria-describedby": describedBy } : {}),
      ...(invalid ? { "aria-invalid": true as const } : {}),
      ...(required ? { "aria-required": true as const } : {}),
    },
  };
  const { classes } = KAESO_FIELD_VARIANTS.layout[layout];
  const beside = layout === "horizontal";
  const parts = (
    <>
      {label && (
        <Label
          id={labelId}
          htmlFor={controlId}
          optional={optional}
          className={beside ? "w-240 shrink-0 @max-settings-row:basis-full" : undefined}
          {...(disabled ? { "data-disabled": "" } : {})}
        >
          {label}
        </Label>
      )}
      <div className={cn("flex min-w-0 flex-col gap-6 field-notes", beside && "flex-1 @max-settings-row:basis-full")}>
        {children}
        {description && (
          <p id={descriptionId} className="text-small wrap-break-word text-pretty text-fg-secondary">
            {description}
          </p>
        )}
        {error && (
          <p id={errorId} className="text-small wrap-break-word text-pretty text-danger-text">
            {error}
          </p>
        )}
      </div>
    </>
  );
  return (
    <FieldContext.Provider value={value}>
      <div ref={refs} className={cn(beside ? "@container min-w-0" : classes, className)} data-disabled={disabled || undefined} {...props}>
        {beside ? <div className={classes}>{parts}</div> : parts}
      </div>
    </FieldContext.Provider>
  );
});
Field.displayName = "Field";

export interface FieldsetProps extends FieldsetHTMLAttributes<HTMLFieldSetElement> {
  legend: ReactNode;
  description?: ReactNode | undefined;
}

export const Fieldset = forwardRef<HTMLFieldSetElement, FieldsetProps>(function Fieldset({ legend, description, className, children, ...props }, ref) {
  const descriptionId = `k-fieldset-${useId()}`;
  return (
    <fieldset
      ref={ref}
      className={cn("flex min-w-0 flex-col gap-16", className)}
      {...props}
      {...(description ? { "aria-describedby": [props["aria-describedby"], descriptionId].filter(Boolean).join(" ") } : {})}
    >
      <legend className={cn("float-none w-full p-0 text-body-lg font-semibold text-fg", description ? "mb-2" : "mb-12")}>{legend}</legend>
      {description && (
        <p id={descriptionId} className="-mb-4 text-small text-pretty text-fg-secondary">
          {description}
        </p>
      )}
      {children}
    </fieldset>
  );
});
Fieldset.displayName = "Fieldset";
