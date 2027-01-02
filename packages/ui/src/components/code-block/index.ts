export * from "@logicplanes/taso/code-block";
/** @deprecated `@logicplanes/taso/code-block` gives these out, starting with `TASO_`; the next minor release removes the names here. */
export {
  TASO_CODE_BLOCK_DEFAULT_VARIANTS as KAESO_CODE_BLOCK_DEFAULT_VARIANTS,
  TASO_CODE_BLOCK_VARIANTS as KAESO_CODE_BLOCK_VARIANTS,
} from "@logicplanes/taso/code-block";
export { JsonView, KAESO_JSON_VIEW_DEFAULT_VARIANTS, KAESO_JSON_VIEW_VARIANTS } from "./json-view.js";
export type { JsonViewProps } from "./json-view.js";
export { DiffView, KAESO_DIFF_VIEW_DEFAULT_VARIANTS, KAESO_DIFF_VIEW_VARIANTS } from "./diff-view.js";
export type { DiffViewProps } from "./diff-view.js";
/** @deprecated Import `tasoShikiTheme` from `@logicplanes/taso/code-block`, which is named `taso`; the next minor release removes this one. */
export { kaesoShikiTheme } from "./kaeso-theme.js";
