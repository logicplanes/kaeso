export * from "@logicplanes/taso/dialog";
/** @deprecated `@logicplanes/taso/dialog` gives these out, starting with `TASO_`; the next minor release removes the names here. */
export {
  TASO_ALERT_DIALOG_DEFAULT_VARIANTS as KAESO_ALERT_DIALOG_DEFAULT_VARIANTS,
  TASO_ALERT_DIALOG_VARIANTS as KAESO_ALERT_DIALOG_VARIANTS,
  TASO_DIALOG_DEFAULT_VARIANTS as KAESO_DIALOG_DEFAULT_VARIANTS,
  TASO_DIALOG_SCOPE_DEFAULT_VARIANTS as KAESO_DIALOG_SCOPE_DEFAULT_VARIANTS,
  TASO_DIALOG_SCOPE_VARIANTS as KAESO_DIALOG_SCOPE_VARIANTS,
  TASO_DIALOG_VARIANTS as KAESO_DIALOG_VARIANTS,
} from "@logicplanes/taso/dialog";
export { KAESO_STEP_DIALOG_DEFAULT_VARIANTS, KAESO_STEP_DIALOG_VARIANTS, StepDialog, useStepDialog } from "./step-dialog.js";
export type { DialogStep, StepDialogControls, StepDialogProps, StepDialogResult } from "./step-dialog.js";
