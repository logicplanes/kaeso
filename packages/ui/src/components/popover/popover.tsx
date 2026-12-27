import { scrollEdges } from "../../hooks/scroll-edges.js";
import { GutterContent, InsetContent, PlateContent } from "../../utils/inset.js";
import { pageBoundary, usePortalContainer } from "../../utils/portal-context.js";
import { forwardRef, useContext, useId, useMemo, useRef, type ReactNode } from "react";
import { Popover as BasePopover } from "@base-ui/react/popover";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { usePopupLayer } from "../../utils/phone-layer.js";
import { useUiText } from "../../i18n/context.js";
import { icons } from "../../icons/vocabulary.js";
import { Button } from "../button/button.js";
import { firstControl } from "../dialog/focus.js";
import { devWarn } from "../../utils/dev.js";
import { PopoverClose, PopoverContext, PopoverRoot, PopoverTrigger } from "./popover-root.js";

export type { PopoverProps } from "./popover-root.js";

export const KAESO_POPOVER_VARIANTS = {
  padding: {
    form: { classes: "px-20", description: "As far in as a dialog's: forms and free content (default)" },
    list: { classes: "px-6 pb-6", description: "Deprecated, the next minor release removes it: a list of rows is a `Menu` or a `SearchMenu`" },
    none: { classes: "", description: "From edge to edge: a calendar, or parts with a line between them" },
  },
  width: {
    auto: { classes: "", description: "As wide as its content (default)" },
    sm: { classes: "w-320", description: "320px: a few settings, a small form" },
    md: { classes: "w-400", description: "400px: sentences, or fields beside each other" },
  },
} as const;
export const KAESO_POPOVER_DEFAULT_VARIANTS = { padding: "form", width: "auto" } as const;

type Side = "top" | "bottom" | "left" | "right";
type Align = "start" | "center" | "end";

const POPUP = "flex flex-col overflow-hidden rounded-popover layer-tone bg-raised text-body text-fg shadow-raised";

export interface PopoverContentProps {
  children: ReactNode;
  side?: Side | undefined;
  align?: Align | undefined;
  sideOffset?: number | undefined;
  /** `list` is deprecated: the next minor release removes it. */
  padding?: keyof typeof KAESO_POPOVER_VARIANTS.padding | undefined;
  width?: keyof typeof KAESO_POPOVER_VARIANTS.width | undefined;
  title?: ReactNode | undefined;
  footer?: ReactNode | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
}

const Content = forwardRef<HTMLDivElement, PopoverContentProps>(function PopoverContent(
  { children, side = "bottom", align = "start", sideOffset = 6, padding = "form", width = "auto", title, footer, className, "aria-label": ariaLabel },
  ref,
) {
  const { inline, trapFocus } = useContext(PopoverContext);
  const layer = usePopupLayer<HTMLDivElement>();
  const t = useUiText();
  const container = usePortalContainer();
  const titleId = useId();
  const popup = useRef<HTMLDivElement | null>(null);
  const body = useRef<HTMLDivElement | null>(null);
  const refs = useMemo(() => mergeRefs(popup, layer.ref, ref), [layer.ref, ref]);
  const bodyRefs = useMemo(() => mergeRefs(body, scrollEdges), []);
  if (!title && !ariaLabel) devWarn("Popover.Content: pass a title or an aria-label, so the popover's dialog has a name.");
  if (trapFocus && !title) devWarn("Popover.Content: one that keeps the focus needs a title, which brings the button that closes it.");
  const phone = layer.phone && !inline;
  // On a phone the button that opened it is dimmed, so its name stands here even where nobody gave it a title.
  const heading = title ?? (phone ? ariaLabel : undefined);
  const form = padding === "form";
  const sheet = layer.sheet && !inline;
  const Title = inline ? "h2" : BasePopover.Title;
  const close = <Button variant="quiet" size="sm" icon={icons.close} aria-label={t("popover.close", "Close")} tooltip={false} />;
  const content = (
    <InsetContent inset={false}>
      {heading && (
        <div
          {...(phone ? { "data-layer-handle": "" } : {})}
          className={cn("relative flex shrink-0 items-start gap-12 px-20 pt-20 pb-8", sheet && "foot:phone-layer-grip foot:text-title-sm")}
        >
          {title ? (
            <Title
              id={titleId}
              className={cn("min-w-0 flex-1 text-body-lg leading-24 font-semibold text-balance wrap-anywhere", sheet && "foot:text-title-sm")}
            >
              {title}
            </Title>
          ) : (
            <span aria-hidden className="min-w-0 flex-1 truncate font-semibold">
              {heading}
            </span>
          )}
          {/* Base UI keeps the focus inside, and the page behind it away from screen readers, only while there is a button that closes it. */}
          {(phone || trapFocus) && (
            <span className="-my-4 -me-10 flex h-32 items-center">
              <PopoverClose>{close}</PopoverClose>
            </span>
          )}
        </div>
      )}
      <div
        ref={bodyRefs}
        className={cn(
          "min-h-0 flex-1 scroll-more overflow-auto overscroll-contain scrollbar-quiet",
          KAESO_POPOVER_VARIANTS.padding[padding].classes,
          form && (heading ? "pt-4" : "pt-20"),
          form && (footer ? "pb-4" : "pb-20"),
          padding === "list" && !heading && "pt-6",
        )}
      >
        <GutterContent padded={form}>
          <PlateContent on={false}>{children}</PlateContent>
        </GutterContent>
      </div>
      {footer && <div className="dialog-actions px-20 pt-12 pb-20">{footer}</div>}
    </InsetContent>
  );
  const look = cn(POPUP, KAESO_POPOVER_VARIANTS.width[width].classes);
  if (inline)
    return (
      <div ref={ref} role="group" {...(title ? { "aria-labelledby": titleId } : { "aria-label": ariaLabel })} className={cn(look, "max-w-full", className)}>
        {content}
      </div>
    );
  return (
    <BasePopover.Portal container={container}>
      <BasePopover.Positioner
        positionMethod="fixed"
        collisionBoundary={pageBoundary()}
        side={side}
        align={align}
        sideOffset={sideOffset}
        collisionPadding={8}
        className={cn("z-50 outline-none", layer.sheet && "foot:phone-sheet")}
      >
        <BasePopover.Popup
          ref={refs}
          // For a finger the popover itself: a field would bring the keyboard up over the rest. Else its first control, not the button that closes it.
          initialFocus={(how) => (phone || how === "touch" ? popup.current : trapFocus && body.current ? firstControl(body.current) : true)}
          data-phone-layer=""
          {...(ariaLabel ? { "aria-label": ariaLabel } : {})}
          className={cn(
            look,
            "z-50 outline-none popup-motion away max-h-(--available-height) max-w-(--available-width)",
            layer.sheet && "foot:phone-sheet-popup foot:phone-plate",
            className,
          )}
        >
          {content}
        </BasePopover.Popup>
      </BasePopover.Positioner>
    </BasePopover.Portal>
  );
});
Content.displayName = "Popover.Content";

export const Popover = Object.assign(PopoverRoot, { Trigger: PopoverTrigger, Content, Close: PopoverClose });
Popover.displayName = "Popover";
