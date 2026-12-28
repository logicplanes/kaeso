import type * as React from "react";
import { forwardRef, type HTMLAttributes, type MouseEvent, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useCutOff } from "../../hooks/use-cut-off.js";
import { TruncatedText } from "../text/truncated.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { Icon, type IconData } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { useUiText } from "../../i18n/context.js";

/** @deprecated The next minor release removes it; a tag has no dot. */
export type TagDot = `viz-${1 | 2 | 3 | 4 | 5 | 6 | 7 | 8}` | "success" | "warning" | "danger" | "info" | "neutral";

export const KAESO_TAG_VARIANTS = {
  size: {
    md: { classes: "h-28 px-10 gap-6 text-small", description: "In a field, a bar or on its own (default)" },
    sm: { classes: "h-24 px-8 gap-4 text-caption", description: "In a row, or where there are many" },
  },
  variant: {
    raised: { classes: "bg-raised shadow-control text-fg", description: "Ringed: what can be pressed or taken away (chosen by itself)" },
    soft: { classes: "bg-fill-2 text-fg", description: "Filled: what only stands there (chosen by itself)" },
    /** @deprecated The next minor release removes it; `pressed` for what is on or off, `Badge` for a word. */
    outline: { classes: "bg-transparent shadow-ring text-fg-secondary", description: "Deprecated: goes with the next minor release. A ring only" },
  },
} as const;

export const KAESO_TAG_DEFAULT_VARIANTS = {
  size: "md",
  /** @deprecated The next minor release removes it with `variant`: a tag looks like what it does. */
  variant: "raised",
} as const;

const PRESS = {
  raised: "material-secondary",
  outline: "material-ghost shadow-ring text-fg-secondary",
  soft: "material-soft bg-fill-2",
  // On or off it has a ring, so it keeps its size; chosen it is filled and its ring is a field's.
  off: "material-ghost shadow-segment text-fg-secondary hover:text-fg",
  on: "material-soft bg-fill-2 shadow-selector hover:bg-fill-3",
} as const;

export interface TagProps extends Omit<HTMLAttributes<HTMLElement>, "children"> {
  children: ReactNode;
  size?: keyof typeof KAESO_TAG_VARIANTS.size | undefined;
  /** @deprecated The next minor release removes it: a tag looks like what it does. */
  variant?: keyof typeof KAESO_TAG_VARIANTS.variant | undefined;
  icon?: IconData | undefined;
  hint?: ReactNode | undefined;
  onRemove?: ((e: MouseEvent<HTMLButtonElement>) => void) | undefined;
  removeLabel?: string | undefined;
  onClick?: ((e: MouseEvent<HTMLElement>) => void) | undefined;
  pressed?: boolean | undefined;
  invalid?: boolean | undefined;
  "data-force"?: string | undefined;
}

export const Tag = forwardRef<HTMLElement, TagProps>(function Tag(
  { children, size = "md", variant, icon, hint, onRemove, removeLabel, onClick, pressed, invalid, className, "data-force": force, ...props },
  ref,
) {
  const t = useUiText();
  const clickable = !!onClick;
  const split = clickable && !!onRemove;
  const [cut, watch] = useCutOff(clickable);
  const md = size === "md";
  const marked = !!icon || !!invalid;
  const start = marked ? (md ? "ps-8" : "ps-6") : split && (md ? "ps-10" : "ps-8");
  const content = (
    <>
      {invalid && <Icon icon={icons.error} size="xs" label={t("tag.invalid", "Not accepted")} className="text-danger-text" />}
      {icon && <Icon icon={icon} size="xs" className="text-fg-secondary" />}
      {clickable ? (
        <span ref={watch} className="min-w-0 truncate">
          {children}
        </span>
      ) : (
        <TruncatedText hint={hint} className="min-w-0 focus-ring-outer">
          {children}
        </TruncatedText>
      )}
    </>
  );
  const forced = force ? { "data-force": force } : {};
  const press = { type: "button" as const, onClick, ...(pressed !== undefined ? { "aria-pressed": pressed } : {}) };
  const Comp = (clickable && !split ? "button" : "span") as "span";
  // The whole button says what is cut off, so it does by keyboard too.
  const said = (button: React.ReactElement) => (
    <Tooltip
      content={
        hint && cut ? (
          <>
            {children} · {hint}
          </>
        ) : (
          (hint ?? children)
        )
      }
      disabled={!hint && !cut}
    >
      {button}
    </Tooltip>
  );
  const el = (
    <Comp
      ref={ref as React.Ref<HTMLSpanElement>}
      {...(clickable && !split ? press : {})}
      {...forced}
      className={cn(
        "inline-flex max-w-full shrink-0 items-center rounded-pill font-medium whitespace-nowrap transition-control",
        KAESO_TAG_VARIANTS.size[size].classes,
        clickable
          ? PRESS[pressed === undefined ? (variant ?? "raised") : pressed ? "on" : "off"]
          : KAESO_TAG_VARIANTS.variant[variant ?? (onRemove ? "raised" : "soft")].classes,
        !clickable && "focus-ring forced-colors:outline forced-colors:-outline-offset-1",
        start,
        onRemove && "pe-2",
        clickable && !split && "relative cursor-pointer focus-ring tap-target",
        split && "ps-0",
        invalid && "ring-invalid text-danger-text",
        className,
      )}
      {...props}
    >
      {split
        ? said(
            <button
              {...press}
              {...forced}
              className={cn(
                "relative inline-flex h-full min-w-0 cursor-pointer items-center rounded-pill focus-ring tap-target",
                md ? "gap-6" : "gap-4",
                start,
              )}
            >
              {content}
            </button>,
          )
        : content}
      {onRemove && (
        <button
          type="button"
          aria-label={
            removeLabel ??
            (typeof children === "string" && children.trim()
              ? t("tag.removeNamed", "Remove {label}", { label: children.trimEnd() })
              : t("tag.remove", "Remove"))
          }
          onClick={(e) => {
            e.stopPropagation();
            onRemove(e);
          }}
          // A finger gets more of the tag's end and the full height, never the name beside it.
          className={cn(
            "relative inline-flex shrink-0 cursor-pointer items-center justify-center rounded-pill material-ghost text-fg-secondary transition-control focus-ring chip-tap coarse:w-32 hover:text-fg",
            md ? "size-24" : "size-20",
          )}
        >
          <Icon icon={icons.close} size="xs" />
        </button>
      )}
    </Comp>
  );
  return clickable && !split ? said(el) : el;
});
Tag.displayName = "Tag";
