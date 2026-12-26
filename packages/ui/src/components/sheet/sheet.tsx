import { GutterContent, InsetContent, PlateContent } from "../../utils/inset.js";
import { usePortalContainer } from "../../utils/portal-context.js";
import { forwardRef, useCallback, useMemo, useState, type ReactElement, type ReactNode } from "react";
import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import { OverNonModalSheet } from "../../utils/over-sheet.js";
import { cn } from "../../utils/cn.js";
import { usePhoneLayer } from "../../utils/phone-layer.js";
import { useLastLook } from "../../utils/last-look.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { useNoKeyboardYet } from "../../utils/keyboard-field.js";
import { useRestoreFocus } from "../../utils/restore-focus.js";
import { useArrives } from "../../hooks/use-arrives.js";
import { useScopedDialog } from "../../utils/dialog-scope.js";
import { icons } from "../../icons/vocabulary.js";
import { Button } from "../button/button.js";
import { useUiText } from "../../i18n/context.js";
import { useResizeMotion } from "../../utils/resize-motion.js";
import { usePhone } from "../../hooks/use-compact.js";
import { useSidebar } from "../sidebar/sidebar-state.js";
import { useScrolledUnder } from "../../hooks/use-scrolled-under.js";

export const KAESO_SHEET_VARIANTS = {
  size: {
    sm: { classes: "w-480", description: "480px (default)" },
    md: { classes: "w-640", description: "640px: the request inspector" },
    lg: { classes: "w-800", description: "800px" },
  },
  side: {
    right: {
      classes: "top-8 right-8 bottom-8 sheet-limits-x foot:phone-whole",
      description: "From the right (default); fills a phone's screen",
    },
    left: {
      classes: "top-8 bottom-8 left-8 sheet-limits-x foot:phone-whole",
      description: "From the left: the mobile sidebar; fills a phone's screen",
    },
    bottom: { classes: "right-8 bottom-(--k-foot) left-8 sheet-limits-y foot:phone-plate", description: "From the bottom: mobile menus" },
  },
} as const;
export const KAESO_SHEET_DEFAULT_VARIANTS = { size: "sm", side: "right" } as const;

export interface SheetProps {
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  onOpenChange?: ((open: boolean) => void) | undefined;
  trigger?: ReactElement | undefined;
  title: ReactNode;
  subtitle?: ReactNode | undefined;
  actions?: ReactNode | undefined;
  size?: keyof typeof KAESO_SHEET_VARIANTS.size | undefined;
  side?: keyof typeof KAESO_SHEET_VARIANTS.side | undefined;
  modal?: boolean | undefined;
  children: ReactNode;
  footer?: ReactNode | undefined;
  inline?: boolean | undefined;
}

function Frame({ title, subtitle, actions, children, footer, inline, onOpenChange, side }: SheetProps) {
  const Title = inline ? "h2" : BaseDialog.Title;
  const t = useUiText();
  const [box, setBox] = useState<HTMLElement | null>(null);
  const grows = side === "bottom";
  const headRef = useCallback((el: HTMLElement | null) => setBox(grows ? (el?.parentElement ?? null) : null), [grows]);
  const { ref, under, scrolled, check } = useScrolledUnder<HTMLDivElement>();
  useResizeMotion(box, check);
  const quiet = useNoKeyboardYet();
  const bodyRef = useMemo(() => mergeRefs(quiet.arrived, ref), [quiet.arrived, ref]);
  const close = (
    <Button
      variant="quiet"
      size="sm"
      icon={icons.close}
      aria-label={t("sheet.close", "Close")}
      tooltip={false}
      {...(inline && onOpenChange ? { onClick: () => onOpenChange(false) } : {})}
    />
  );
  return (
    <>
      <div
        ref={headRef}
        data-sheet-header=""
        {...(grows ? { "data-layer-handle": "" } : {})}
        className={cn(
          "flex shrink-0 flex-wrap items-start gap-x-8 px-20 pt-20 pb-16 transition-control",
          scrolled && "hairline-b-strong",
          grows && !inline && "foot:phone-layer-grip",
        )}
      >
        <Title className="min-w-0 flex-1 pe-4 text-title-sm font-semibold text-fg text-balance wrap-anywhere">{title}</Title>
        {actions && <div className="-my-4 flex h-32 shrink-0 items-center gap-8">{actions}</div>}
        <span className="-me-10 -my-4 flex h-32 shrink-0 items-center">{inline ? close : <BaseDialog.Close render={close} />}</span>
        {/* Under the title and its actions alike, so an id on a phone keeps the header's whole width. */}
        {subtitle && <span className="min-w-0 basis-full pt-8 mono text-small text-fg-secondary wrap-break-word">{subtitle}</span>}
      </div>
      <div
        ref={bodyRef}
        inert={!inline && quiet.inert}
        data-dialog-body=""
        className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-20 pt-4 pb-20 scrollbar-quiet"
      >
        <GutterContent>
          <PlateContent on={false}>{children}</PlateContent>
        </GutterContent>
      </div>
      {footer && (
        <div data-sheet-footer="" className={cn("dialog-actions px-20 pt-16 pb-20 transition-control", under && "hairline-t-strong")}>
          {footer}
        </div>
      )}
    </>
  );
}

function useShownContent(props: SheetProps): SheetProps {
  const [shown, setShown] = useState(props);
  if (props.open !== false && shown !== props) setShown(props);
  if (props.open !== false) return props;
  const { title, subtitle, actions, children, footer } = shown;
  return { ...props, title, subtitle, actions, children, footer };
}

export const Sheet = forwardRef<HTMLDivElement, SheetProps>(function Sheet(current, ref) {
  const props = useShownContent(current);
  const { open, defaultOpen, onOpenChange, trigger, size = "sm", side = "right", modal = true, inline } = props;
  const box = cn(
    "flex flex-col overflow-hidden rounded-sheet bg-raised text-fg shadow-dialog outline-none",
    // One as tall as the window is a page of its own: it keeps the surface of the page's cards, where a small plate stands out.
    side === "bottom" ? "layer-tone" : KAESO_SHEET_VARIANTS.size[size].classes,
  );
  const focus = useRestoreFocus(open, () => modal);
  const { railed } = useSidebar();
  const phone = usePhone();
  const container = usePortalContainer();
  const settled = useScopedDialog(inline ? false : open);
  const shown = useArrives(open);
  const look = useLastLook();
  const layer = usePhoneLayer<HTMLDivElement>(side === "bottom");
  const refs = useMemo(() => mergeRefs(ref, look, layer.ref), [ref, look, layer.ref]);
  if (inline)
    return (
      <div ref={ref} className={cn(box, "h-560")}>
        <Frame {...props} />
      </div>
    );
  return (
    <BaseDialog.Root
      {...(shown !== undefined ? { open: shown } : {})}
      {...(defaultOpen !== undefined ? { defaultOpen } : {})}
      {...(onOpenChange ? { onOpenChange: (o: boolean) => onOpenChange(o) } : {})}
      modal={modal}
      disablePointerDismissal={!modal}
      onOpenChangeComplete={settled}
    >
      {trigger && <BaseDialog.Trigger render={trigger} />}
      <BaseDialog.Portal container={container}>
        {modal && <BaseDialog.Backdrop data-backdrop="" className="fixed inset-0 z-40 bg-overlay backdrop-motion away" />}
        <BaseDialog.Popup
          ref={refs}
          data-side={side}
          data-phone-layer=""
          initialFocus={focus.initialFocus}
          finalFocus={focus.finalFocus}
          className={cn(
            "fixed z-40 sheet-motion away",
            railed && !phone && "sheet-beside-rail",
            box,
            KAESO_SHEET_VARIANTS.side[side].classes,
            !modal && side !== "bottom" && "sheet-inspector",
          )}
        >
          <InsetContent inset={false}>
            <OverNonModalSheet value={!modal}>
              <Frame {...props} />
            </OverNonModalSheet>
          </InsetContent>
        </BaseDialog.Popup>
      </BaseDialog.Portal>
    </BaseDialog.Root>
  );
});
Sheet.displayName = "Sheet";
