import { scrollEdges } from "../../hooks/scroll-edges.js";
import { GutterContent, InsetContent, PlateContent } from "../../utils/inset.js";
import { pageBoundary, usePortalContainer } from "../../utils/portal-context.js";
import { forwardRef, useMemo, useRef, type ReactNode } from "react";
import { Popover as BasePopover } from "@base-ui/react/popover";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { PhoneLayerHead, usePopupLayer } from "../../utils/phone-layer.js";
import { useUiText } from "../../i18n/context.js";
import { icons } from "../../icons/vocabulary.js";
import { Button } from "../button/button.js";
import { devWarn } from "../../utils/dev.js";
import { PopoverClose, PopoverRoot, PopoverTrigger } from "./popover-root.js";

export type { PopoverProps } from "./popover-root.js";

export const KAESO_POPOVER_VARIANTS = {
  padding: {
    form: { classes: "p-16", description: "16px: forms and free content (default)" },
    list: { classes: "p-6", description: "6px: lists of rows, concentric with their 8px corners" },
    none: { classes: "p-0", description: "No padding: calendars and custom layouts" },
  },
} as const;
export const KAESO_POPOVER_DEFAULT_VARIANTS = { padding: "form" } as const;

// The head's words stand on the same edge as the content under them: 20px in on a phone, whatever part of it the popup pads.
const HEAD = { form: "px-0", list: "px-10", none: "px-20" } as const;
const SHEET = { form: "foot:px-20 foot:pt-0 foot:pb-20", list: "foot:pt-0", none: "" } as const;

type Side = "top" | "bottom" | "left" | "right";
type Align = "start" | "center" | "end";

export const POPOVER_POPUP =
  "z-50 rounded-popover layer-tone bg-raised text-body text-fg shadow-raised outline-none popup-motion away max-h-(--available-height) max-w-(--available-width) overflow-auto overscroll-contain scroll-more scrollbar-quiet";

export interface PopoverContentProps {
  children: ReactNode;
  side?: Side | undefined;
  align?: Align | undefined;
  sideOffset?: number | undefined;
  padding?: keyof typeof KAESO_POPOVER_VARIANTS.padding | undefined;
  title?: ReactNode | undefined;
  footer?: ReactNode | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
}

const Content = forwardRef<HTMLDivElement, PopoverContentProps>(function PopoverContent(
  { children, side = "bottom", align = "start", sideOffset = 6, padding = "form", title, footer, className, "aria-label": ariaLabel },
  ref,
) {
  const layer = usePopupLayer<HTMLDivElement>();
  const t = useUiText();
  const popup = useRef<HTMLDivElement | null>(null);
  const refs = useMemo(() => mergeRefs(popup, layer.ref, ref, scrollEdges), [layer.ref, ref]);
  if (!title && !ariaLabel) devWarn("Popover.Content: pass a title or an aria-label, so the popover's dialog has a name.");
  return (
    <BasePopover.Portal container={usePortalContainer()}>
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
          // On a phone a field that took the focus by itself would bring the keyboard up over the list it searches.
          {...(layer.phone ? { initialFocus: popup } : {})}
          data-phone-layer=""
          {...(ariaLabel ? { "aria-label": ariaLabel } : {})}
          className={cn(
            POPOVER_POPUP,
            KAESO_POPOVER_VARIANTS.padding[padding].classes,
            layer.sheet && ["foot:phone-sheet-popup foot:phone-plate", SHEET[padding]],
            className,
          )}
        >
          {layer.phone && (
            <PhoneLayerHead
              // Its first field stands as far under the title as in a dialog.
              className={cn(HEAD[padding], title && padding === "form" && "mb-12")}
              // Base UI keeps the focus in it, and the page behind it away from screen readers, only while it holds a close button.
              close={
                <PopoverClose>
                  <Button variant="quiet" size="sm" icon={icons.close} aria-label={t("popover.close", "Close")} tooltip={false} className="-my-4 -mr-8" />
                </PopoverClose>
              }
            >
              {title ?? ariaLabel}
            </PhoneLayerHead>
          )}
          {title && (
            <BasePopover.Title className={cn("mb-12 text-body-lg font-semibold text-fg wrap-anywhere", layer.sheet && "foot:sr-only")}>
              {title}
            </BasePopover.Title>
          )}
          <InsetContent inset={false}>
            <GutterContent padded={padding === "form"}>
              <PlateContent on={false}>{children}</PlateContent>
            </GutterContent>
            {footer && <div className={cn("dialog-actions pt-16", padding !== "form" && "px-16 pb-16")}>{footer}</div>}
          </InsetContent>
        </BasePopover.Popup>
      </BasePopover.Positioner>
    </BasePopover.Portal>
  );
});
Content.displayName = "Popover.Content";

export const Popover = Object.assign(PopoverRoot, { Trigger: PopoverTrigger, Content, Close: PopoverClose });
Popover.displayName = "Popover";
