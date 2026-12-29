import { forwardRef, useEffect, useId, useMemo, useRef, useState, type ButtonHTMLAttributes, type ReactElement, type ReactNode } from "react";
import { Popover as BasePopover } from "@base-ui/react/popover";
import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { usePhoneSheet } from "../../hooks/use-phone.js";
import { usePhoneLayer } from "../../utils/phone-layer.js";
import { pageBoundary, usePortalContainer } from "../../utils/portal-context.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "../icon/icon.js";
import { Button } from "../button/button.js";
import { Spinner, useDelayedLoading } from "../loader/loader.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { KAESO_SELECT_VARIANTS } from "../select/select.js";
import { useUiText } from "../../i18n/context.js";
import { joinIds, showsText, useHiddenDescription } from "../../utils/hidden-description.js";
import { CommandListHeightContext } from "./height.js";
import { preloadCommandList } from "./load-list.js";

export const KAESO_PICKER_POPOVER_VARIANTS = {
  width: {
    sm: { classes: "w-320", description: "320px: providers and short lists" },
    md: { classes: "w-400", description: "400px (default)" },
    lg: { classes: "w-560", description: "560px: models with their details" },
    field: { classes: "w-400 min-w-anchor", description: "As wide as the field it opens from, and at least 400px: a form" },
  },
} as const;

// The page a button stands on comes first; then its list, so that a press finds it there.
const LIST_AFTER = 2000;
// As the console's own rule (src/shell/still.ts): nothing ahead of time where data is saved or the line is as slow as 2G.
const savesData = () => {
  const line = (navigator as Navigator & { connection?: { saveData?: boolean | undefined; effectiveType?: string | undefined } | undefined }).connection;
  return line?.saveData === true || /2g/.test(line?.effectiveType ?? "");
};

export interface PickerPopoverProps {
  trigger: ReactElement;
  title: string;
  open?: boolean | undefined;
  onOpenChange?: ((open: boolean) => void) | undefined;
  width?: keyof typeof KAESO_PICKER_POPOVER_VARIANTS.width | undefined;
  align?: "start" | "end" | undefined;
  children: ReactNode;
}

export const PickerPopover = forwardRef<HTMLDivElement, PickerPopoverProps>(function PickerPopover(
  { trigger, title, open, onOpenChange, width = "md", align = "start", children },
  ref,
) {
  const t = useUiText();
  const container = usePortalContainer();
  const phone = usePhoneSheet();
  const layer = usePhoneLayer<HTMLDivElement>();
  const refs = useMemo(() => mergeRefs(layer.ref, ref), [layer.ref, ref]);
  // Held here, so one that is open stays open when a turned phone makes a sheet of it or a popover again.
  const [own, setOwn] = useState(false);
  const [held, setHeld] = useState<number>();
  const popup = useRef<HTMLDivElement | null>(null);
  useEffect(() => {
    if (savesData()) return;
    const timer = setTimeout(preloadCommandList, LIST_AFTER);
    return () => clearTimeout(timer);
  }, []);
  const popupRefs = useMemo(() => mergeRefs(popup, ref), [ref]);
  const state = {
    open: open ?? own,
    onOpenChange: (o: boolean) => {
      setOwn(o);
      onOpenChange?.(o);
    },
  };
  if (phone)
    return (
      <BaseDialog.Root {...state}>
        <BaseDialog.Trigger render={trigger} onPointerEnter={preloadCommandList} onFocus={preloadCommandList} />
        <BaseDialog.Portal container={container}>
          <BaseDialog.Backdrop data-backdrop="" className="fixed inset-0 z-50 bg-overlay backdrop-motion away" />
          <BaseDialog.Popup
            ref={refs}
            data-phone-layer=""
            data-side="bottom"
            className="foot:phone-picker foot:phone-plate z-50 flex flex-col overflow-hidden layer-tone bg-raised text-fg shadow-dialog outline-none sheet-motion away"
          >
            <div data-layer-handle="" className="foot:phone-layer-grip relative flex min-h-60 shrink-0 items-center gap-12 px-20 pt-12 pb-4">
              <BaseDialog.Title className="min-w-0 flex-1 text-title-sm font-semibold text-fg text-balance wrap-anywhere">{title}</BaseDialog.Title>
              <BaseDialog.Close
                render={
                  <Button variant="quiet" size="sm" className="-mr-10" icon={icons.close} aria-label={t("pickerPopover.close", "Close")} tooltip={false} />
                }
              />
            </div>
            <CommandListHeightContext.Provider value="fill">{children}</CommandListHeightContext.Provider>
          </BaseDialog.Popup>
        </BaseDialog.Portal>
      </BaseDialog.Root>
    );
  return (
    <BasePopover.Root
      {...state}
      modal={false}
      // A list over its field would come down with every letter of a search that leaves fewer rows, and take the search along.
      onOpenChangeComplete={(o) => setHeld(o && popup.current?.dataset.side === "top" ? popup.current.offsetHeight : undefined)}
    >
      <BasePopover.Trigger render={trigger} onPointerEnter={preloadCommandList} onFocus={preloadCommandList} />
      <BasePopover.Portal container={container}>
        <BasePopover.Positioner
          positionMethod="fixed"
          collisionBoundary={pageBoundary()}
          side="bottom"
          align={align}
          sideOffset={6}
          collisionPadding={8}
          className="z-50 outline-none"
        >
          <BasePopover.Popup
            ref={popupRefs}
            aria-label={title}
            {...(held ? { style: { minHeight: held } } : {})}
            className={cn(
              "flex max-w-(--available-width) flex-col overflow-hidden rounded-popover layer-tone bg-raised text-fg shadow-raised outline-none popup-motion away",
              KAESO_PICKER_POPOVER_VARIANTS.width[width].classes,
            )}
          >
            <CommandListHeightContext.Provider value="popover">{children}</CommandListHeightContext.Provider>
          </BasePopover.Popup>
        </BasePopover.Positioner>
      </BasePopover.Portal>
    </BasePopover.Root>
  );
});
PickerPopover.displayName = "PickerPopover";

export interface PickerTriggerProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children"> {
  appearance?: keyof typeof KAESO_SELECT_VARIANTS.appearance | undefined;
  size?: keyof typeof KAESO_SELECT_VARIANTS.size | undefined;
  fullWidth?: boolean | undefined;
  invalid?: boolean | undefined;
  /** Shown to be read and copied, not changed. */
  readOnly?: boolean | undefined;
  /** What it lists is on its way; it opens all the same. */
  loading?: boolean | undefined;
  /** Why it is off: it stays in the tab order to say so. */
  disabledReason?: string | undefined;
  /** What the field leaves out, said under the pointer; the open list says it to everybody. */
  hint?: string | undefined;
  /** `false`: something else stands in the arrow's place, such as a cross that takes the choice back. */
  arrow?: boolean | undefined;
  placeholder?: ReactNode | undefined;
  children?: ReactNode | undefined;
  "aria-label"?: string | undefined;
  "data-force"?: string | undefined;
}

export const PickerTrigger = forwardRef<HTMLButtonElement, PickerTriggerProps>(function PickerTrigger(
  {
    appearance = "default",
    size = "md",
    fullWidth,
    invalid,
    readOnly = false,
    loading = false,
    disabledReason,
    hint,
    arrow = true,
    placeholder,
    children,
    className,
    type = "button",
    "aria-label": ariaLabel,
    "aria-describedby": describedBy,
    disabled,
    onFocus,
    onBlur,
    onClickCapture,
    ...props
  },
  ref,
) {
  const [focused, setFocused] = useState(false);
  const reason = disabled ? disabledReason : undefined;
  // A natively disabled button that holds focus drops it to <body>; stay focusable until it blurs.
  const held = !!disabled && (focused || !!reason);
  const read = readOnly && !disabled;
  const spinning = useDelayedLoading(loading && !disabled);
  const empty = children === undefined || children === null || children === false;
  const shows = showsText(empty ? placeholder : children);
  const purpose = useHiddenDescription(shows ? ariaLabel : undefined);
  // A label names the button in place of its text, so the text says what is chosen.
  const valueId = useId();
  const descriptions = joinIds(purpose.id, props.id && !ariaLabel && !empty && valueId, describedBy);
  return (
    <>
      <Tooltip content={reason ?? ""} disabled={!reason}>
        <button
          ref={ref}
          type={type}
          data-picker=""
          data-static=""
          {...props}
          {...(held ? { "aria-disabled": true, "data-disabled": "" } : { disabled })}
          {...(read ? { "data-readonly": "", "aria-haspopup": undefined, "aria-expanded": undefined } : {})}
          {...(loading ? { "aria-busy": true } : {})}
          onFocus={(e) => {
            setFocused(true);
            onFocus?.(e);
          }}
          onBlur={(e) => {
            setFocused(false);
            onBlur?.(e);
          }}
          onClickCapture={(e) => {
            if (held || read) {
              e.preventDefault();
              e.stopPropagation();
            }
            onClickCapture?.(e);
          }}
          {...(!shows && ariaLabel ? { "aria-label": ariaLabel } : {})}
          {...(descriptions ? { "aria-describedby": descriptions } : {})}
          {...(invalid ? { "aria-invalid": true } : {})}
          className={cn(
            "group/picker relative inline-flex min-w-0 cursor-pointer items-center justify-between rounded-pill font-medium whitespace-nowrap transition-control tap-target disabled:cursor-not-allowed",
            KAESO_SELECT_VARIANTS.size[size].classes,
            read ? "material-field cursor-text font-regular select-all" : KAESO_SELECT_VARIANTS.appearance[appearance].classes,
            invalid && appearance !== "default" && "ring-invalid",
            fullWidth && "w-full",
            !arrow && "pr-36",
            className,
          )}
        >
          <Tooltip content={hint ?? ""} disabled={!hint}>
            <span
              id={valueId}
              className={cn(
                "flex min-w-0 flex-1 items-center truncate text-start group-disabled/picker:opacity-40",
                empty ? "font-regular text-fg-tertiary" : "group-disabled/picker:text-fg",
              )}
            >
              {empty ? placeholder : children}
            </span>
          </Tooltip>
          {!read && arrow && (
            <span className="flex shrink-0 text-fg-tertiary group-disabled/picker:opacity-40">
              {spinning ? <Spinner size="sm" /> : <Icon icon={icons.chevronDown} size="sm" />}
            </span>
          )}
        </button>
      </Tooltip>
      {purpose.node}
    </>
  );
});
PickerTrigger.displayName = "PickerTrigger";
