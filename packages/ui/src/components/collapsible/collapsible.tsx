import { forwardRef, useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { flushSync } from "react-dom";
import { Collapsible as BaseCollapsible } from "@base-ui/react/collapsible";
import { cn } from "../../utils/cn.js";
import { figures } from "../../utils/figures.js";
import { PlateContent, useOnPlate } from "../../utils/inset.js";
import { useControllable } from "../../utils/use-controllable.js";
import { useUiText } from "../../i18n/context.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "../icon/icon.js";
import { TruncatedText } from "../text/truncated.js";

export const KAESO_COLLAPSIBLE_VARIANTS = {
  state: {
    closed: { classes: "", description: "Closed: one quiet line, the arrow before the title pointing right (default)" },
    open: {
      classes: "bg-fill-1 forced-colors:outline forced-colors:-outline-offset-1",
      description: "Open: the arrow turns down, and one soft surface lies under the title and its content; within another open part it draws none of its own",
    },
  },
} as const;
export const KAESO_COLLAPSIBLE_DEFAULT_VARIANTS = { state: "closed" } as const;

const HEAD =
  "flex min-h-40 w-full cursor-pointer items-start rounded-group px-12 py-10 text-start text-body text-fg transition-control focus-ring-inset coarse:min-h-44 coarse:py-12";

export interface CollapsibleProps {
  title: ReactNode;
  children: ReactNode;
  open?: boolean | undefined;
  defaultOpen?: boolean | undefined;
  onOpenChange?: ((open: boolean) => void) | undefined;
  hint?: ReactNode | undefined;
  flush?: boolean | undefined;
  keepMounted?: boolean | undefined;
  className?: string | undefined;
}

export const Collapsible = forwardRef<HTMLDivElement, CollapsibleProps>(function Collapsible(
  { title, children, open: openProp, defaultOpen = false, onOpenChange, hint, flush = false, keepMounted = true, className },
  ref,
) {
  const t = useUiText();
  const nested = useOnPlate();
  const [open, setOpen] = useControllable(openProp, defaultOpen, onOpenChange);
  const [faulty, setFaulty] = useState(false);
  const isOpen = useRef(open);
  isOpen.current = open;
  const show = useCallback(() => {
    if (!isOpen.current) setOpen(true);
  }, [setOpen]);
  const head = useRef<HTMLButtonElement>(null);
  const content = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    if (!open && content.current?.contains(document.activeElement)) head.current?.focus({ preventScroll: true });
  }, [open]);

  const present = keepMounted || open;
  useEffect(() => {
    const inside = content.current;
    if (!inside) return;
    const look = () => setFaulty(!!inside.querySelector("[aria-invalid=true]"));
    // The browser gives the focus to the field it refuses right after this event, so the part has to be open by then.
    const refuse = () => flushSync(show);
    look();
    const observer = new MutationObserver(look);
    observer.observe(inside, { subtree: true, childList: true, attributeFilter: ["aria-invalid"] });
    inside.addEventListener("invalid", refuse, true);
    return () => {
      observer.disconnect();
      inside.removeEventListener("invalid", refuse, true);
    };
  }, [show, present]);

  useEffect(() => {
    if (faulty) show();
  }, [faulty, show]);

  const fault = faulty && !open;
  const surface = open && !nested;
  return (
    <BaseCollapsible.Root
      ref={ref}
      open={open}
      onOpenChange={setOpen}
      className={cn(
        "flex min-w-0 flex-col rounded-group transition-control",
        !nested && "soft-plate",
        surface && KAESO_COLLAPSIBLE_VARIANTS.state.open.classes,
        flush && "-mx-12",
        className,
      )}
    >
      <BaseCollapsible.Trigger
        ref={head}
        data-part-head=""
        className={cn(HEAD, surface ? "hover:bg-fill-2 active:bg-fill-3" : "hover:bg-fill-1 active:bg-fill-2")}
      >
        {/* The arrow is drawn 5px inside its box, so the box is pulled out by 5px. Turned it is wider: the point off its centre moves it 2px in. */}
        <span className="-ms-5 me-5 flex h-20 shrink-0 items-center text-fg-secondary">
          <Icon icon={icons.chevronRight} size="sm" style={{ transformOrigin: "56% 56%" }} className="collapse-turn" />
        </span>
        {fault ? (
          // What is wrong is never cut off: without room beside the title it stands under it.
          <span className="flex min-w-0 flex-1 flex-wrap gap-x-12">
            <span className="min-w-0 flex-auto font-medium wrap-break-word">{title}</span>
            <span className="text-small leading-body text-danger-text">{t("collapsible.fault", "Check the fields inside")}</span>
          </span>
        ) : (
          <>
            <span className="min-w-0 font-medium wrap-break-word">{title}</span>
            {hint && (
              // Its text needs 64px: with less it falls onto a second line, which is cut off.
              <span className="flex h-20 min-w-0 flex-1 flex-wrap overflow-hidden ps-12 text-end">
                <span className="h-20 w-0" />
                <TruncatedText className={cn("min-w-0 flex-1 basis-64 text-small leading-body text-fg-secondary", figures(hint))}>{hint}</TruncatedText>
              </span>
            )}
          </>
        )}
      </BaseCollapsible.Trigger>
      <BaseCollapsible.Panel className="collapse-motion" hiddenUntilFound={keepMounted}>
        <div ref={content} className={cn("collapse-body", nested ? "pb-4" : "on-soft-plate")}>
          <PlateContent>{children}</PlateContent>
        </div>
      </BaseCollapsible.Panel>
    </BaseCollapsible.Root>
  );
});
Collapsible.displayName = "Collapsible";
