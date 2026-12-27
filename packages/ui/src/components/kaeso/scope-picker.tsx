import { forwardRef } from "react";
import type { FieldWrapProps } from "../field/use-field-control.js";
import { ModelPicker, type ModelScope } from "../playground/model-picker.js";

export const KAESO_SCOPE_PICKER_VARIANTS = {
  size: {
    sm: { classes: "", description: "32px pill: toolbars and table filters" },
    md: { classes: "", description: "36px pill: forms and dialogs (default)" },
  },
} as const;
export const KAESO_SCOPE_PICKER_DEFAULT_VARIANTS = { size: "md" } as const;

/** @deprecated `ModelPickerProvider` says the same. */
export interface ScopePickerProvider {
  id: string;
  name?: string | undefined;
  connected?: boolean | undefined;
  /** Listed only while the search has text, or once chosen: a provider few limits name. */
  searchOnly?: boolean | undefined;
}

/** @deprecated `ModelPickerOption` says the same. */
export interface ScopePickerModel {
  value: string;
  provider: string;
  model?: string | undefined;
  name?: string | undefined;
  deprecated?: boolean | undefined;
}

/** @deprecated `ModelScope` is its new name. */
export type ScopePickerValue = ModelScope;

/** @deprecated `ModelPicker` with `multiple` and `wholeProviders` takes the same. */
export interface ScopePickerProps extends FieldWrapProps {
  providers: ScopePickerProvider[];
  models: ScopePickerModel[];
  value?: ScopePickerValue | undefined;
  defaultValue?: ScopePickerValue | undefined;
  onValueChange?: ((value: ScopePickerValue) => void) | undefined;
  everyLabel?: string | undefined;
  size?: keyof typeof KAESO_SCOPE_PICKER_VARIANTS.size | undefined;
  disabled?: boolean | undefined;
  "aria-label"?: string | undefined;
  "data-force"?: string | undefined;
  className?: string | undefined;
}

/** @deprecated `<ModelPicker multiple wholeProviders fullWidth appearance="default">` is the same field; goes with the next minor release. */
export const ScopePicker = forwardRef<HTMLButtonElement, ScopePickerProps>(function ScopePicker({ models, everyLabel, size = "md", ...props }, ref) {
  return <ModelPicker ref={ref} multiple wholeProviders fullWidth appearance="default" size={size} options={models} allLabel={everyLabel} {...props} />;
});
ScopePicker.displayName = "ScopePicker";
