import { forwardRef, type ElementType, type HTMLAttributes, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useFullText } from "../../hooks/use-full-text.js";
import { Tooltip } from "../tooltip/tooltip.js";

export const KAESO_TEXT_VARIANTS = {
  variant: {
    /** @deprecated The next minor release removes it; `caption`, nothing one reads is smaller. */
    micro: { classes: "text-micro font-medium", description: "Deprecated: goes with the next minor release. Too small to read" },
    caption: { classes: "text-caption font-medium", description: "The label over a column or beside a chart" },
    small: { classes: "text-small", description: "The second line: who, when, how many, and what explains the line above" },
    body: { classes: "text-body", description: "Names, values, sentences (default)" },
    "body-lg": { classes: "text-body-lg font-medium", description: "The sentence that leads a page; with `semibold` the heading of a section" },
    "title-sm": { classes: "text-title-sm font-semibold", description: "The title of a window, or of a page with a bar" },
    title: { classes: "text-title font-semibold", description: "The title of a page with nothing on it yet" },
    "title-lg": { classes: "text-title-lg font-semibold", description: "The title of a settings page, or of a page that stands alone, such as sign-in" },
    display: { classes: "text-display font-semibold", description: "The title of a site's page" },
    /** @deprecated The next minor release removes it; `Stat` for a figure at a glance. */
    metric: { classes: "text-metric font-medium tabular", description: "Deprecated: goes with the next minor release. A big figure, which is `Stat`" },
  },
  tone: {
    default: { classes: "text-fg", description: "What one reads first (default)" },
    secondary: { classes: "text-fg-secondary", description: "What one reads second: the lightest grey for words that say something" },
    tertiary: { classes: "text-fg-tertiary", description: "What says nothing by itself: a dash, never, none, the number of a line" },
    danger: { classes: "text-danger-text", description: "It failed or is lost, and the words say so" },
    success: { classes: "text-success-text", description: "It worked, and the words say so" },
    warning: { classes: "text-warning-text", description: "Look at it soon, and the words say why" },
    info: { classes: "text-info-text", description: "News, or something on its way, and the words say what" },
    inherit: { classes: "text-inherit", description: "The color of the text around it" },
  },
  weight: {
    regular: { classes: "font-regular", description: "400" },
    medium: { classes: "font-medium", description: "500 (480 in dark mode)" },
    semibold: { classes: "font-semibold", description: "600 (580 in dark mode)" },
  },
} as const;
export const KAESO_TEXT_DEFAULT_VARIANTS = { variant: "body", tone: "default" } as const;

export type TextVariant = keyof typeof KAESO_TEXT_VARIANTS.variant;
export type TextTone = keyof typeof KAESO_TEXT_VARIANTS.tone;
export type TextWeight = keyof typeof KAESO_TEXT_VARIANTS.weight;

export interface TextProps extends HTMLAttributes<HTMLElement> {
  variant?: TextVariant | undefined;
  tone?: TextTone | undefined;
  weight?: TextWeight | undefined;
  mono?: boolean | undefined;
  tabular?: boolean | undefined;
  truncate?: boolean | undefined;
  lines?: 2 | undefined;
  as?: ElementType | undefined;
  children?: ReactNode | undefined;
}

// Two lines of each type style, from its line height: the room `lines` keeps below 1024px.
const TWO_LINES: Partial<Record<TextVariant, string>> = {
  micro: "min-h-32",
  caption: "min-h-32",
  small: "min-h-36",
  body: "min-h-40",
  "body-lg": "min-h-44",
  "title-sm": "min-h-48",
  title: "min-h-52",
  "title-lg": "min-h-64",
  metric: "min-h-64",
};

export const Text = forwardRef<HTMLElement, TextProps>(function Text(
  { variant = "body", tone = "default", weight, mono, tabular, truncate, lines, as, className, children, ...props },
  ref,
) {
  const Comp = (as ?? "span") as ElementType;
  // Where a tooltip already stands around it, that one explains the text.
  const explained = "data-base-ui-tooltip-trigger" in props;
  const { full, stop, ref: watched } = useFullText(children, (!!truncate || lines === 2) && !explained, ref);
  const title = variant === "display" || variant.startsWith("title");
  const el = (
    <Comp
      ref={watched}
      className={cn(
        KAESO_TEXT_VARIANTS.variant[variant].classes,
        KAESO_TEXT_VARIANTS.tone[tone].classes,
        weight && KAESO_TEXT_VARIANTS.weight[weight].classes,
        mono && "mono",
        mono && variant === "body" && "text-small",
        tabular && "tabular",
        // Balancing lets a line wrap again, so never with truncate.
        truncate ? "block min-w-0 truncate" : title && "text-balance",
        lines === 2 && cn("block min-w-0 line-clamp-2 lg:line-clamp-1 lg:min-h-0", TWO_LINES[variant]),
        stop && "rounded-code focus-ring",
        className,
      )}
      {...(stop ? { tabIndex: 0 } : {})}
      {...props}
    >
      {children}
    </Comp>
  );
  if (!full) return el;
  return (
    <Tooltip content={full} shape="multiline">
      {el}
    </Tooltip>
  );
});
Text.displayName = "Text";
