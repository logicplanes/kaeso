import { forwardRef, useState, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon, type IconData } from "../icon/icon.js";
import { Button } from "../button/button.js";
import { Spinner } from "../loader/loader.js";
import { useUiText } from "../../i18n/context.js";
import { devWarn } from "../../utils/dev.js";

export const KAESO_BANNER_VARIANTS = {
  tone: {
    neutral: { classes: "bg-fill-1 text-fg", description: "How something is, nothing to do about it: a grey mark before the words (default)" },
    info: { classes: "bg-fill-1 text-fg", description: "News: a blue mark before the words" },
    success: { classes: "bg-fill-1 text-fg", description: "Something worked: a green mark before the words" },
    warning: { classes: "bg-fill-1 text-fg", description: "Attention needed soon: an amber mark before the words" },
    danger: { classes: "bg-fill-1 text-fg", description: "Something failed or will fail: a red mark before the words" },
  },
  layout: {
    inline: {
      classes: "flex min-h-56 w-full flex-col justify-center rounded-group px-20 py-12",
      description: "Among cards, sections and fields: a flat plate, its icon where a card's words begin (default)",
    },
    list: {
      classes: "mx-gutter mb-8 flex min-h-56 flex-col justify-center rounded-group px-12 py-12",
      description: "Above a list that runs from edge to edge: the plate keeps to the page's gutter, its icon where the rows' words begin",
    },
    full: {
      classes: "w-full px-gutter py-10 hairline-b-strong",
      description: "Across the top of the panel for global notices: its icon on the gutter, a hairline at its foot",
    },
  },
} as const;
export const KAESO_BANNER_DEFAULT_VARIANTS = { tone: "neutral", layout: "inline" } as const;

const ICON: Record<keyof typeof KAESO_BANNER_VARIANTS.tone, IconData> = {
  neutral: icons.info,
  info: icons.info,
  success: icons.success,
  warning: icons.warning,
  danger: icons.error,
};
const ICON_TONE = {
  neutral: "text-fg-secondary",
  info: "text-info-text",
  success: "text-success-text",
  warning: "text-warning-text",
  danger: "text-danger-text",
} as const;

export interface BannerProps {
  tone?: keyof typeof KAESO_BANNER_VARIANTS.tone | undefined;
  layout?: keyof typeof KAESO_BANNER_VARIANTS.layout | undefined;
  title?: ReactNode | undefined;
  children?: ReactNode | undefined;
  icon?: IconData | undefined;
  loading?: boolean | undefined;
  actions?: ReactNode | undefined;
  onDismiss?: (() => void) | undefined;
  className?: string | undefined;
}

export const Banner = forwardRef<HTMLDivElement, BannerProps>(function Banner(
  { tone = "neutral", layout = "inline", title, children, icon, loading, actions, onDismiss, className },
  ref,
) {
  const [hidden, setHidden] = useState(false);
  const t = useUiText();
  if (hidden) return null;
  const dismissible = onDismiss && (tone === "neutral" || tone === "info");
  if (onDismiss && !dismissible) devWarn(`Banner: a ${tone} banner can't be dismissed; it stays until its cause is fixed, so onDismiss is ignored.`);
  return (
    <div
      ref={ref}
      role={tone === "danger" ? "alert" : "status"}
      data-k-banner={layout}
      className={cn(
        "@container forced-colors:outline forced-colors:-outline-offset-1",
        KAESO_BANNER_VARIANTS.tone[tone].classes,
        KAESO_BANNER_VARIANTS.layout[layout].classes,
        className,
      )}
    >
      <div className={cn("flex items-start gap-8", actions && "@banner:items-center")}>
        {/* The actions stand beside the words where a sentence keeps a readable width, a title alone its one line; otherwise under them. */}
        <div className="flex min-w-0 flex-1 flex-wrap items-center gap-y-12">
          <div className={cn("flex min-w-0 flex-auto items-start gap-8", children && "basis-320")}>
            {loading ? <Spinner className="mt-2 text-fg-secondary" /> : <Icon icon={icon ?? ICON[tone]} size="sm" className={cn("mt-2", ICON_TONE[tone])} />}
            <div className="flex min-w-0 flex-1 flex-col gap-2 text-body wrap-anywhere">
              {title && <span className="font-medium text-fg">{title}</span>}
              {children && <div className={cn("text-pretty", title && "text-small text-fg-secondary")}>{children}</div>}
            </div>
          </div>
          {actions && <div className="ms-24 flex flex-wrap items-center gap-8">{actions}</div>}
        </div>
        {dismissible && (
          <Button
            variant="ghost"
            icon={icons.close}
            aria-label={t("banner.dismiss", "Dismiss")}
            size="xs"
            className="-my-2 -me-6 hover:bg-fill-2 active:bg-fill-3"
            onClick={() => {
              setHidden(true);
              onDismiss?.();
            }}
          />
        )}
      </div>
    </div>
  );
});
Banner.displayName = "Banner";
