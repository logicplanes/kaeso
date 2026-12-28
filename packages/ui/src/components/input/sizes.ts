import type { IconSize } from "../icon/icon.js";

// By name, as a table that reads another table's classes keeps both in every bundle, used or not.
export const FIELD_SM = "h-32 px-12 gap-6 text-body";
export const FIELD_MD = "h-36 px-16 gap-8 text-body";
export const FIELD_LG = "h-40 px-18 gap-8 text-body";
export const FIELD_XL = "h-48 px-22 gap-8 text-body-lg";

export const KAESO_INPUT_GROUP_VARIANTS = {
  size: {
    sm: { classes: FIELD_SM, description: "32px: toolbars and compact forms" },
    md: { classes: FIELD_MD, description: "36px: the default" },
    lg: { classes: FIELD_LG, description: "40px: for older code only" },
    xl: { classes: FIELD_XL, description: "48px: sign-in and setup forms" },
  },
} as const;
export type InputSize = keyof typeof KAESO_INPUT_GROUP_VARIANTS.size;

export const LEADING: Record<InputSize, string> = { sm: "pl-10", md: "pl-14", lg: "pl-16", xl: "pl-20" };
export const INPUT_ICON_SIZE: Record<InputSize, IconSize> = { sm: "sm", md: "sm", lg: "md", xl: "lg" };

/** A field's arrow or cross at its end. */
export const END_BUTTON =
  "relative inline-flex size-28 shrink-0 items-center justify-center rounded-pill text-fg-tertiary transition-control tap-target hover:bg-raised-hover hover:text-fg disabled:pointer-events-none";
