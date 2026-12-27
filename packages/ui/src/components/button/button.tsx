import { forwardRef, useRef, useState, type ButtonHTMLAttributes, type FocusEvent, type MouseEvent, type ReactElement, type ReactNode, type Ref } from "react";
import { cn } from "../../utils/cn.js";
import { useLinkComponent, isExternalHref, NewTabNote } from "../../utils/link-provider.js";
import { warnMissingName, warnStylingClassName } from "../../utils/dev.js";
import { Icon, type IconData, type IconSize } from "../icon/icon.js";
import { Spinner, useDelayedLoading } from "../loader/loader.js";
import { Kbd } from "../kbd/kbd.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { SwapText } from "../swap-text/swap-text.js";
import { useTruncated } from "../../hooks/use-truncated.js";

export const KAESO_BUTTON_VARIANTS = {
  variant: {
    primary: { classes: "material-primary", description: "A flat ink fill. Exactly one per view." },
    secondary: { classes: "material-secondary", description: "Raised, with a hairline ring and no shadow. The default." },
    ghost: { classes: "material-ghost", description: "Transparent until hovered: toolbars, rows, quiet actions; filled while `pressed`" },
    quiet: {
      classes: "material-ghost text-fg-secondary hover:text-fg active:text-fg open:text-fg",
      description: "A ghost in secondary text that darkens on hover: actions inside a field (clear, reveal, copy)",
    },
    /** @deprecated The next minor release removes it; `ghost` with `pressed` for what is on, `secondary` for an action. */
    soft: {
      classes: "material-soft",
      description: "Deprecated: goes with the next minor release. A fill without a ring",
    },
    selector: {
      classes: "material-selector font-regular text-fg-secondary hover:text-fg active:text-fg",
      description: "With `pressed`, a box to tick in a select's pill: an on-or-off filter in a row of selects",
    },
    danger: { classes: "material-danger", description: "The destructive confirm, with the primary's material" },
    "danger-secondary": { classes: "material-danger-secondary", description: "Raised with danger text; tints on hover. Destructive triggers." },
    link: {
      classes:
        "bg-transparent text-fg underline decoration-fg-tertiary decoration-1 underline-offset-3 hover:decoration-current active:decoration-current open:decoration-current disabled:text-fg-disabled disabled:decoration-current",
      description: "Text with an underline, for actions inside sentences",
    },
  },
  size: {
    xs: { classes: "h-24 px-10 gap-4 text-caption font-medium ghost-end:-mr-10 ghost-start:-ml-10", description: "24px: inside rows and tables only" },
    sm: { classes: "h-32 px-12 gap-6 text-body font-medium ghost-end:-mr-12 ghost-start:-ml-12", description: "32px: pages, toolbars, headers, settings rows" },
    md: { classes: "h-36 px-16 gap-6 text-body font-medium ghost-end:-mr-16 ghost-start:-ml-16", description: "36px: forms and dialogs. The default" },
    /** @deprecated The next minor release removes it; `md` in a form, `xl` on a page of its own. */
    lg: {
      classes: "h-40 px-18 gap-8 text-body font-medium ghost-end:-mr-18 ghost-start:-ml-18",
      description: "40px. Deprecated: goes with the next minor release",
    },
    xl: {
      classes: "h-48 px-22 gap-8 text-body-lg font-medium ghost-end:-mr-22 ghost-start:-ml-22",
      description: "48px: sign-in and setup forms, empty-state actions",
    },
  },
  shape: {
    pill: { classes: "rounded-pill", description: "A button with a label is a pill" },
    circle: {
      classes: "rounded-pill p-0 justify-center",
      description: "A button with `icon` and no label is a circle of the same height",
    },
  },
} as const;
export const KAESO_BUTTON_DEFAULT_VARIANTS = { variant: "secondary", size: "md", shape: "pill" } as const;

export type ButtonVariant = keyof typeof KAESO_BUTTON_VARIANTS.variant;
export type ButtonSize = keyof typeof KAESO_BUTTON_VARIANTS.size;
export type ButtonShape = keyof typeof KAESO_BUTTON_VARIANTS.shape;

const LEADING_ICON_PADDING: Record<ButtonSize, string> = { xs: "pl-8", sm: "pl-10", md: "pl-14", lg: "pl-16", xl: "pl-20" };
const TRAILING_ICON_PADDING: Record<ButtonSize, string> = { xs: "pr-8", sm: "pr-10", md: "pr-14", lg: "pr-16", xl: "pr-20" };
// At a line's end the drawing stands on the edge, as a label does, not the empty circle around it.
const CIRCLE: Record<ButtonSize, string> = {
  xs: "size-24 ghost-end:-mr-5 ghost-start:-ml-5",
  sm: "size-32 ghost-end:-mr-8 ghost-start:-ml-8",
  md: "size-36 ghost-end:-mr-10 ghost-start:-ml-10",
  lg: "size-40 ghost-end:-mr-10 ghost-start:-ml-10",
  xl: "size-48 ghost-end:-mr-12 ghost-start:-ml-12",
};
// The spinner and its gap, taken back, so the word of a full-width button stays where it was.
const SPINNER_BESIDE: Record<ButtonSize, number> = { xs: -18, sm: -22, md: -22, lg: -28, xl: -28 };
export const BUTTON_ICON_SIZE: Record<ButtonSize, IconSize> = { xs: "xs", sm: "sm", md: "sm", lg: "md", xl: "lg" };

const ARIA_KEY: Record<string, string> = {
  cmd: "Meta",
  ctrl: "Control",
  alt: "Alt",
  option: "Alt",
  shift: "Shift",
  enter: "Enter",
  esc: "Escape",
  backspace: "Backspace",
  tab: "Tab",
  up: "ArrowUp",
  down: "ArrowDown",
  left: "ArrowLeft",
  right: "ArrowRight",
};

function Tick({ on, off }: { on: boolean; off: boolean }) {
  return (
    <span aria-hidden data-choice="" className="flex" {...(on ? { "data-checked": "" } : {})} {...(off ? { "data-disabled": "" } : {})}>
      <span className="flex size-16 items-center justify-center rounded-checkbox choice-mark">
        <svg viewBox="0 0 12 12" className="size-12" fill="none">
          <path
            d="M2.5 6.25 4.9 8.5 9.5 3.75"
            stroke="currentColor"
            strokeWidth="1.75"
            strokeLinecap="round"
            strokeLinejoin="round"
            pathLength={1}
            className="check-draw"
          />
        </svg>
      </span>
    </span>
  );
}

// aria-keyshortcuts lists chords only, so a sequence ("G then L") gets none; "mod" is offered as both platforms' chord.
function ariaKeyShortcuts(keys: string[] | string[][]): string | undefined {
  const chord = (Array.isArray(keys[0]) ? (keys.length === 1 ? keys[0] : []) : keys) as string[];
  if (!chord.length) return undefined;
  const join = (mod: string) =>
    chord.map((k) => (k.toLowerCase() === "mod" ? mod : (ARIA_KEY[k.toLowerCase()] ?? (k.length === 1 ? k.toUpperCase() : k)))).join("+");
  return chord.some((k) => k.toLowerCase() === "mod") ? `${join("Meta")} ${join("Control")}` : join("");
}

export function buttonClasses({
  variant = KAESO_BUTTON_DEFAULT_VARIANTS.variant,
  size = KAESO_BUTTON_DEFAULT_VARIANTS.size,
  shape = KAESO_BUTTON_DEFAULT_VARIANTS.shape,
  leading = false,
  trailing = false,
  fullWidth = false,
}: {
  variant?: ButtonVariant | undefined;
  size?: ButtonSize | undefined;
  shape?: ButtonShape | undefined;
  leading?: boolean | undefined;
  trailing?: boolean | undefined;
  fullWidth?: boolean | undefined;
} = {}) {
  return cn(
    "relative inline-flex max-w-full shrink-0 select-none ghost-start:max-w-none ghost-end:max-w-none items-center justify-center whitespace-nowrap no-underline",
    "cursor-pointer transition-control tap-target disabled:cursor-not-allowed",
    KAESO_BUTTON_VARIANTS.size[size].classes,
    KAESO_BUTTON_VARIANTS.shape[shape].classes,
    shape === "circle" && CIRCLE[size],
    shape === "pill" && leading && variant !== "link" && LEADING_ICON_PADDING[size],
    shape === "pill" && trailing && variant !== "link" && TRAILING_ICON_PADDING[size],
    // The selector's own ring turns to ink, as a select's does; a second one around it would say the same twice.
    variant !== "selector" && "focus-ring",
    variant === "link" && "-mx-2 h-auto rounded-code px-2 align-baseline outline-offset-0",
    KAESO_BUTTON_VARIANTS.variant[variant].classes,
    // Under a thumb a full-width button in a layer is as high as the buttons at its foot.
    fullWidth && (variant === "selector" ? "w-full justify-start" : "w-full foot:in-data-phone-layer:min-h-48"),
  );
}

interface CommonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children"> {
  variant?: ButtonVariant | undefined;
  size?: ButtonSize | undefined;
  loading?: boolean | undefined;
  disabledReason?: string | undefined;
  href?: string | undefined;
  download?: string | undefined;
  target?: string | undefined;
  rel?: string | undefined;
  fullWidth?: boolean | undefined;
  static?: boolean | undefined;
  pressed?: boolean | undefined;
  onPressedChange?: ((pressed: boolean) => void) | undefined;
  "data-force"?: string | undefined;
}

export interface PillButtonProps extends CommonProps {
  children: ReactNode;
  icon?: never | undefined;
  leadingIcon?: IconData | undefined;
  trailingIcon?: IconData | undefined;
  shortcut?: string[] | string[][] | undefined;
  count?: number | undefined;
  reserveLabels?: ReactNode[] | undefined;
}

export interface CircleButtonProps extends CommonProps {
  icon: IconData;
  "aria-label": string;
  children?: never | undefined;
  shortcut?: string[] | string[][] | undefined;
  tooltip?: boolean | undefined;
  tooltipSide?: "top" | "bottom" | "left" | "right" | undefined;
}

/** An icon-only button with a picture, such as a client's logo, in the icon's place. */
export interface PictureButtonProps extends Omit<CircleButtonProps, "icon"> {
  icon: ReactElement;
}

export type ButtonProps = PillButtonProps | CircleButtonProps | PictureButtonProps;

type EveryProp = CommonProps &
  Omit<PillButtonProps, keyof CommonProps | "icon" | "children"> &
  Pick<CircleButtonProps, "tooltip" | "tooltipSide"> & { icon?: IconData | ReactElement | undefined; children?: ReactNode | undefined };

export const Button = forwardRef<HTMLButtonElement | HTMLAnchorElement, ButtonProps>(function Button(props, ref) {
  const {
    variant = KAESO_BUTTON_DEFAULT_VARIANTS.variant,
    size = KAESO_BUTTON_DEFAULT_VARIANTS.size,
    loading = false,
    disabled = false,
    disabledReason,
    href,
    download,
    target,
    rel,
    fullWidth,
    static: still = false,
    pressed,
    onPressedChange,
    className,
    type,
    onClick,
    onFocus,
    onBlur,
    icon,
    children,
    leadingIcon,
    trailingIcon,
    shortcut,
    count,
    reserveLabels,
    tooltip,
    tooltipSide = "top",
    ...rest
  } = props as EveryProp;
  const LinkComp = useLinkComponent();
  const [focused, setFocused] = useState(false);
  const labelRef = useRef<HTMLSpanElement>(null);
  warnStylingClassName("Button", className);

  const spinning = useDelayedLoading(loading);
  const busy = loading || spinning;
  const isCircle = icon !== undefined;
  const name = rest["aria-label"];
  const iconSize = BUTTON_ICON_SIZE[size];
  const spinnerSize = iconSize === "lg" ? "md" : iconSize;
  const ticks = !isCircle && !leadingIcon && variant === "selector" && pressed !== undefined;
  if (isCircle) warnMissingName("Button", !!name);

  // A natively disabled button that holds focus drops it to <body>; stay focusable until it blurs.
  const softDisabled = (!!disabledReason || focused) && disabled;
  const cut = useTruncated(labelRef, !isCircle);
  // Where a word fills the button there is no room beside it, and the button never grows: the spinner stands in the word's place.
  const spinnerAt = leadingIcon || ticks ? "icon" : fullWidth && !cut ? "beside" : "word";
  const describe = !!disabledReason && disabled && disabledReason !== name;
  const inert = busy || softDisabled;
  const classes = cn(
    buttonClasses({
      variant,
      size,
      shape: isCircle ? "circle" : "pill",
      leading: !!leadingIcon || ticks,
      trailing: !!trailingIcon || !!shortcut || count !== undefined,
      fullWidth: !!fullWidth,
    }),
    pressed && !disabled && (variant === "selector" || variant === "quiet") && "text-fg",
    busy && "cursor-progress",
    size === "xs" && count !== undefined && !trailingIcon && !shortcut && "pr-2",
    className,
  );

  const content = isCircle ? (
    spinning ? (
      <Spinner size={spinnerSize} />
    ) : Array.isArray(icon) ? (
      <Icon icon={icon as IconData} size={iconSize} />
    ) : (
      (icon as ReactElement)
    )
  ) : (
    <>
      {spinning && spinnerAt !== "word" ? (
        <Spinner size={spinnerSize} {...(spinnerAt === "beside" ? { style: { marginInlineStart: SPINNER_BESIDE[size] } } : {})} />
      ) : leadingIcon ? (
        <Icon icon={leadingIcon} size={iconSize} />
      ) : ticks ? (
        <Tick on={pressed} off={disabled} />
      ) : null}
      <span ref={labelRef} className={cn("min-w-0 truncate", spinning && spinnerAt === "word" && "opacity-0")}>
        {reserveLabels ? <SwapText reserve={reserveLabels}>{children}</SwapText> : children}
      </span>
      {count !== undefined && (
        <span
          className={cn(
            "inline-flex h-20 min-w-20 items-center justify-center rounded-pill px-6 text-caption font-medium tabular",
            variant === "primary" ? "bg-on-ink/15 text-on-ink" : variant === "danger" ? "bg-on-danger/20 text-on-danger" : "bg-fill-2 text-fg-secondary",
          )}
        >
          {count}
        </span>
      )}
      {shortcut && (
        <Kbd
          aria-hidden
          data-shortcut=""
          keys={shortcut}
          tone={variant === "primary" || variant === "danger" ? "onInk" : "default"}
          className={cn(variant === "danger" && "kbd-on-danger")}
        />
      )}
      {trailingIcon && <Icon icon={trailingIcon} size={iconSize} />}
      {spinning && spinnerAt === "word" && <Spinner size={spinnerSize} className="absolute inset-0 m-auto" />}
    </>
  );

  const keyShortcuts = shortcut && ariaKeyShortcuts(shortcut);

  const handleClick = (e: MouseEvent<HTMLButtonElement & HTMLAnchorElement>) => {
    if (inert) {
      e.preventDefault();
      return;
    }
    onClick?.(e as MouseEvent<HTMLButtonElement>);
    if (pressed !== undefined && !e.defaultPrevented) onPressedChange?.(!pressed);
  };

  const handleFocus = (e: FocusEvent<HTMLButtonElement & HTMLAnchorElement>) => {
    setFocused(true);
    onFocus?.(e as FocusEvent<HTMLButtonElement>);
  };
  const handleBlur = (e: FocusEvent<HTMLButtonElement & HTMLAnchorElement>) => {
    setFocused(false);
    onBlur?.(e as FocusEvent<HTMLButtonElement>);
  };

  const common = {
    className: classes,
    ...(rest as object),
    ...(still ? { "data-static": "" } : {}),
    ...(keyShortcuts ? { "aria-keyshortcuts": keyShortcuts } : {}),
    ...(busy ? { "aria-busy": true, "data-loading": "" } : {}),
    onClick: handleClick,
    onFocus: handleFocus,
    onBlur: handleBlur,
  };
  let el: ReactElement;
  if (href && !disabled) {
    const saves = download !== undefined;
    const Anchor = saves ? "a" : LinkComp;
    const external = !saves && isExternalHref(href);
    const opens = target ?? (external ? "_blank" : undefined);
    const relation = rel ?? (external ? "noopener noreferrer" : undefined);
    el = (
      <Anchor
        ref={ref as Ref<HTMLAnchorElement>}
        {...common}
        href={href}
        {...(saves ? { download } : {})}
        {...(opens ? { target: opens } : {})}
        {...(relation ? { rel: relation } : {})}
      >
        {content}
        {/* The label names the action; where it opens is said after it, as Link says it, so both read the same. */}
        {opens === "_blank" ? <NewTabNote /> : null}
      </Anchor>
    );
  } else {
    el = (
      <button
        ref={ref as Ref<HTMLButtonElement>}
        {...common}
        type={type ?? "button"}
        disabled={disabled && !softDisabled}
        {...(ticks ? { "data-choice-row": "" } : {})}
        {...(pressed !== undefined ? { "aria-pressed": pressed } : {})}
        {...(softDisabled ? { "aria-disabled": true, "data-disabled": "" } : {})}
        {...(describe ? { "aria-description": disabledReason } : {})}
      >
        {content}
      </button>
    );
  }

  const reasonShown = !!disabledReason && !!disabled;
  // The Tooltip stays mounted when it has nothing to say: unwrapping would remount the button and drop its focus.
  return isCircle ? (
    <Tooltip
      content={reasonShown ? disabledReason : name}
      side={tooltipSide}
      disabled={!reasonShown && (tooltip === false || disabled)}
      {...(shortcut && !reasonShown ? { shortcut } : {})}
    >
      {el}
    </Tooltip>
  ) : (
    <Tooltip content={reasonShown ? disabledReason : cut ? children : ""} disabled={!reasonShown && !cut}>
      {el}
    </Tooltip>
  );
});
Button.displayName = "Button";
