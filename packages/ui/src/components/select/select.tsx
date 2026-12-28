import { pageBoundary, usePortalContainer } from "../../utils/portal-context.js";
import { Fragment, forwardRef, useCallback, useRef, useState, type ReactNode } from "react";
import { CSPProvider } from "@base-ui/react/csp-provider";
import { Select as BaseSelect } from "@base-ui/react/select";
import { cn } from "../../utils/cn.js";
import { warnStylingClassName } from "../../utils/dev.js";
import { useField } from "../field/field.js";
import { useFieldControl, type FieldWrapProps } from "../field/use-field-control.js";
import { Icon, type IconData } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { MENU_ICON, MENU_ITEM, MENU_LABEL, MENU_POPUP, MENU_SEPARATOR } from "../menu/styles.js";
import { PhoneLayerHead, usePopupLayer } from "../../utils/phone-layer.js";
import { scrollEdges } from "../../hooks/scroll-edges.js";
import { listStyle, useLayoutWidth } from "../../hooks/use-layout-width.js";
import { useCutOff } from "../../hooks/use-cut-off.js";
import { useInDialog } from "../../utils/inset.js";
import { useUiText } from "../../i18n/context.js";
import { Spinner, useDelayedLoading } from "../loader/loader.js";
import { Tooltip } from "../tooltip/tooltip.js";
import { OptionCheckbox } from "./option-checkbox.js";
import { INPUT_ICON_SIZE, LEADING } from "../input/sizes.js";

export const KAESO_SELECT_VARIANTS = {
  appearance: {
    default: {
      classes: "material-selector font-regular",
      description: "A pill with the same ring, hover and focus as a text input, its value in the input's regular weight (default)",
    },
    ghost: {
      classes: "material-ghost focus-ring font-medium text-fg-secondary hover:text-fg active:text-fg focus-visible:text-fg open:text-fg",
      description: "Inline in settings rows: “GPT-5 mini (default) ⌄”",
    },
    header: {
      classes: "material-ghost focus-ring font-medium text-fg",
      description: "Transparent until hovered, in full text colour: a column header's model",
    },
  },
  size: {
    sm: {
      classes: "h-32 pl-12 pr-8 gap-6 text-body ghost-end:-mr-8 ghost-start:-ml-12",
      description: "32px: settings rows and toolbars; the chevron centred in the pill's end, as in every field",
    },
    md: { classes: "h-36 pl-16 pr-10 gap-8 text-body ghost-end:-mr-10 ghost-start:-ml-16", description: "36px (default)" },
    lg: { classes: "h-40 pl-18 pr-12 gap-8 text-body ghost-end:-mr-12 ghost-start:-ml-18", description: "40px: for older code only" },
    xl: { classes: "h-48 pl-22 pr-16 gap-8 text-body-lg ghost-end:-mr-16 ghost-start:-ml-22", description: "48px: sign-in and setup forms" },
  },
} as const;
export const KAESO_SELECT_DEFAULT_VARIANTS = { appearance: "default", size: "md" } as const;

export interface SelectOption {
  value: string;
  label: ReactNode;
  textValue?: string | undefined;
  description?: ReactNode | undefined;
  icon?: IconData | undefined;
  /** What stands for it in a picture, such as a provider's mark: before its label in the list and on the field. */
  leading?: ReactNode | undefined;
  group?: string | undefined;
  disabled?: boolean | undefined;
}

interface BaseProps extends FieldWrapProps {
  options: SelectOption[];
  placeholder?: ReactNode | undefined;
  size?: keyof typeof KAESO_SELECT_VARIANTS.size | undefined;
  appearance?: keyof typeof KAESO_SELECT_VARIANTS.appearance | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  readOnly?: boolean | undefined;
  loading?: boolean | "quiet" | undefined;
  name?: string | undefined;
  id?: string | undefined;
  open?: boolean | undefined;
  onOpenChange?: ((open: boolean) => void) | undefined;
  invalid?: boolean | undefined;
  icon?: IconData | undefined;
  fullWidth?: boolean | undefined;
  "aria-label"?: string | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}
export interface SingleSelectProps extends BaseProps {
  multiple?: false | undefined;
  value?: string | null | undefined;
  defaultValue?: string | null | undefined;
  onValueChange?: ((value: string) => void) | undefined;
}
export interface MultiSelectProps extends BaseProps {
  multiple: true;
  value?: string[] | undefined;
  defaultValue?: string[] | undefined;
  onValueChange?: ((value: string[]) => void) | undefined;
}
export type SelectProps = SingleSelectProps | MultiSelectProps;

function groupsOf(options: SelectOption[]) {
  const out: { group: string | undefined; items: SelectOption[] }[] = [];
  for (const o of options) {
    const last = out[out.length - 1];
    if (last && last.group === o.group) last.items.push(o);
    else out.push({ group: o.group, items: [o] });
  }
  return out;
}

export const Select = forwardRef<HTMLButtonElement, SelectProps>(function Select(props, ref) {
  const {
    options,
    placeholder: placeholderProp,
    size = "md",
    appearance = "default",
    readOnly = false,
    loading = false,
    name,
    id,
    open,
    onOpenChange,
    invalid,
    icon,
    fullWidth,
    label,
    error,
    required,
    className,
    multiple,
    "aria-label": ariaLabel,
    "data-force": force,
  } = props;
  warnStylingClassName("Select", className);
  const t = useUiText();
  const inDialog = useInDialog();
  const placeholder = placeholderProp ?? t("select.placeholder", "Not set");
  const field = useField();
  // Disabled with a reason it stays in the tab order, so the reason can be read.
  const fc = useFieldControl(props);
  const { disabled, reason } = fc;
  const wrong = !!(invalid || error || field?.invalid);
  const spinning = useDelayedLoading(loading === true);
  const read = readOnly && !disabled;
  const still = read || !!loading || !!reason;
  const [atEnd, setAtEnd] = useState(false);
  const [cut, watchCut] = useCutOff();
  const trigger = useRef<HTMLButtonElement | null>(null);
  const triggerWidth = useLayoutWidth(trigger);
  const { ref: layer, phone, sheet } = usePopupLayer<HTMLDivElement>();
  const layerTitle =
    ariaLabel ?? (typeof label === "string" ? label : field?.labelId && phone ? document.getElementById(field.labelId)?.textContent : undefined);
  const setTrigger = useCallback(
    (el: HTMLButtonElement | null) => {
      trigger.current = el;
      if (el) setAtEnd(!!el.closest("[data-line-end]"));
      if (typeof ref === "function") ref(el);
      else if (ref) ref.current = el;
    },
    [ref],
  );
  const byValue = new Map(options.map((o) => [o.value, o]));
  // An option may stand for nothing in particular, such as "The model's default" with the value "": that is an answer too.
  const answered = (props.value ?? props.defaultValue) === "" && byValue.has("");
  const textOf = (v: string) => {
    const o = byValue.get(v);
    return o?.textValue ?? (typeof o?.label === "string" ? o.label : v);
  };
  // What a tooltip can say that the field doesn't: why it is off, the whole of a value that is cut off, or all that "+2" stands for.
  const [held, setHeld] = useState<string | string[] | null>(props.defaultValue ?? null);
  const chosen = [props.value !== undefined ? props.value : held].flat().flatMap((v) => (v === null ? [] : [textOf(v)]));
  const tip = reason ? (label ? "" : reason) : cut || chosen.length > 1 ? chosen.join(", ") : "";
  const given = {
    ...(multiple ? { multiple } : {}),
    ...(props.value !== undefined ? { value: props.value } : {}),
    ...(props.defaultValue !== undefined ? { defaultValue: props.defaultValue } : {}),
  } as Pick<BaseSelect.Root.Props<string, boolean>, "multiple" | "value" | "defaultValue">;
  const change = (value: unknown) => {
    if (props.multiple ? !Array.isArray(value) : typeof value !== "string") return;
    setHeld(value as string | string[]);
    (props.onValueChange as ((value: unknown) => void) | undefined)?.(value);
  };
  const control = (
    <BaseSelect.Root
      {...given}
      onValueChange={change}
      {...((field?.required ?? required) ? { required: true } : {})}
      {...(disabled && !reason ? { disabled } : {})}
      {...(still ? { readOnly: true } : {})}
      {...(name ? { name } : {})}
      {...(open !== undefined ? { open } : {})}
      onOpenChange={(o: boolean, details: BaseSelect.Root.ChangeEventDetails) => {
        if (o && still) details.cancel();
        else onOpenChange?.(o);
      }}
      itemToStringLabel={(v: unknown) => textOf(String(v))}
      modal={phone}
    >
      <Tooltip content={tip} disabled={!tip}>
        <BaseSelect.Trigger
          ref={setTrigger}
          {...(id ? { id } : {})}
          {...fc.controlProps}
          {...(ariaLabel ? { "aria-label": ariaLabel } : {})}
          {...(wrong ? { "aria-invalid": true } : {})}
          {...(reason ? { "aria-disabled": true } : {})}
          {...(loading ? { "aria-busy": true } : {})}
          {...(force ? { "data-force": force } : {})}
          className={cn(
            "group/trigger relative inline-flex min-w-0 cursor-pointer items-center justify-between rounded-pill whitespace-nowrap transition-control tap-target disabled:cursor-not-allowed",
            KAESO_SELECT_VARIANTS.size[size].classes,
            icon && LEADING[size],
            // Read only it is a field that is read, whatever it looks like where one chooses.
            read
              ? ["material-field field-reach cursor-text font-regular select-all", size === "sm" ? "pr-12" : "pr-16"]
              : KAESO_SELECT_VARIANTS.appearance[appearance].classes,
            loading && "cursor-progress",
            wrong && appearance !== "default" && "ring-invalid",
            fullWidth && "w-full",
            fc.className,
          )}
        >
          {icon && <Icon icon={icon} size={INPUT_ICON_SIZE[size]} className="text-fg-tertiary group-disabled/trigger:text-fg-disabled" />}
          <BaseSelect.Value
            className={cn(
              "flex min-w-0 flex-1 text-start",
              !answered && "data-placeholder:font-regular data-placeholder:text-fg-tertiary group-disabled/trigger:data-placeholder:text-fg-disabled",
            )}
          >
            {(value: unknown) => {
              const [first, ...more] = Array.isArray(value) ? value.map(String) : value == null ? [] : [String(value)];
              const leading = first === undefined ? undefined : byValue.get(first)?.leading;
              const shown = first === undefined ? undefined : multiple ? textOf(first) : (byValue.get(first)?.label ?? first);
              return (
                <>
                  {!multiple && leading && <span className="flex shrink-0 pe-8">{leading}</span>}
                  <span ref={watchCut} className="min-w-0 truncate">
                    {shown === undefined || shown === "" ? placeholder : shown}
                  </span>
                  {more.length > 0 && (
                    <>
                      {" "}
                      <span className="shrink-0 pl-4 tabular">{t("select.more", "+{count}", { count: String(more.length) })}</span>
                    </>
                  )}
                </>
              );
            }}
          </BaseSelect.Value>
          {!read && (
            <BaseSelect.Icon className="flex shrink-0 text-fg-tertiary group-disabled/trigger:text-fg-disabled">
              {spinning ? <Spinner size="sm" /> : <Icon icon={icons.chevronDown} size="sm" />}
            </BaseSelect.Icon>
          )}
        </BaseSelect.Trigger>
      </Tooltip>
      <CSPProvider disableStyleElements>
        <BaseSelect.Portal container={usePortalContainer()}>
          <BaseSelect.Positioner
            positionMethod="fixed"
            collisionBoundary={pageBoundary()}
            alignItemWithTrigger={false}
            align={atEnd ? "end" : "start"}
            sideOffset={6}
            collisionPadding={8}
            className={cn("z-50 outline-none", sheet && "foot:phone-sheet")}
          >
            <BaseSelect.Popup
              ref={layer}
              data-phone-layer=""
              data-select-popup=""
              className={cn(MENU_POPUP, "relative min-w-anchor overflow-hidden", sheet && "foot:phone-sheet-popup foot:phone-plate foot:px-10 foot:pt-0")}
              style={listStyle(
                triggerWidth,
                inDialog,
                options.some((o) => o.description),
              )}
            >
              {phone && <PhoneLayerHead>{layerTitle}</PhoneLayerHead>}
              <BaseSelect.List
                ref={scrollEdges}
                className="-m-6 flex min-h-0 flex-col overflow-y-auto overscroll-contain p-6 outline-none scroll-more scrollbar-quiet"
              >
                {groupsOf(options).map((g, gi) => (
                  <Fragment key={g.group ?? `g${gi}`}>
                    {gi > 0 && <div role="presentation" className={MENU_SEPARATOR} />}
                    <BaseSelect.Group className="flex flex-col">
                      {g.group && <BaseSelect.GroupLabel className={MENU_LABEL}>{g.group}</BaseSelect.GroupLabel>}
                      {g.items.map((o) => (
                        <BaseSelect.Item
                          key={o.value}
                          value={o.value}
                          {...(o.disabled ? { disabled: true } : {})}
                          label={o.textValue ?? (typeof o.label === "string" ? o.label : o.value)}
                          className={cn(MENU_ITEM, "group/opt", o.description && "disabled:text-fg-tertiary")}
                        >
                          {multiple && (
                            <span className="pointer-events-none flex">
                              <OptionCheckbox />
                            </span>
                          )}
                          {o.icon && <Icon icon={o.icon} size="sm" className={cn(MENU_ICON, o.description && "self-start mt-10")} />}
                          {o.leading && <span className={cn("flex shrink-0", o.description && "self-start mt-8")}>{o.leading}</span>}
                          <span className={cn("flex min-w-0 flex-1 flex-col", o.description ? "gap-2 py-8" : "py-6")}>
                            <BaseSelect.ItemText className="wrap-break-word whitespace-normal text-pretty">{o.label}</BaseSelect.ItemText>
                            {o.description && <span className="text-small font-regular whitespace-normal text-pretty text-fg-secondary">{o.description}</span>}
                          </span>
                          {!multiple && (
                            <BaseSelect.ItemIndicator
                              keepMounted
                              className={cn(
                                "flex size-16 shrink-0 items-center justify-center text-fg opacity-0 data-selected:opacity-100",
                                o.description && "self-start mt-10",
                              )}
                            >
                              <Icon icon={icons.check} size="sm" />
                            </BaseSelect.ItemIndicator>
                          )}
                        </BaseSelect.Item>
                      ))}
                    </BaseSelect.Group>
                  </Fragment>
                ))}
              </BaseSelect.List>
            </BaseSelect.Popup>
          </BaseSelect.Positioner>
        </BaseSelect.Portal>
      </CSPProvider>
    </BaseSelect.Root>
  );
  return fc.wrap(control);
});
Select.displayName = "Select";
