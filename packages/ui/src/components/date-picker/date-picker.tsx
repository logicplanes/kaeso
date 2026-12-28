import { forwardRef, useCallback, useEffect, useId, useMemo, useReducer, useRef, useState, type ButtonHTMLAttributes, type ReactNode } from "react";
import type { DateRange } from "react-day-picker";
import type { CalendarProps } from "../calendar/calendar.js";
import { cn } from "../../utils/cn.js";
import { useControllable } from "../../utils/use-controllable.js";
import { useCutOff } from "../../hooks/use-cut-off.js";
import { useField } from "../field/field.js";
import { useFieldControl, type FieldWrapProps } from "../field/use-field-control.js";
import { Icon } from "../icon/icon.js";
import { Spinner, useDelayedLoading } from "../loader/loader.js";
import { icons } from "../../icons/vocabulary.js";
import { InputGroup } from "../input/input-group.js";
import { END_BUTTON, INPUT_ICON_SIZE } from "../input/sizes.js";
import { PopoverRoot, PopoverTrigger } from "../popover/popover-root.js";
import { Tooltip } from "../tooltip/tooltip.js";
import type { Formatters } from "../../format/index.js";
import { lazyModule, preload, type LazyModule } from "../../utils/lazy-module.js";
import { whenIdle } from "../../utils/when-idle.js";
import { englishText, useUiText, type UiText } from "../../i18n/context.js";
import { useFormatters } from "../../i18n/formatters.js";
import { joinIds, useHiddenDescription } from "../../utils/hidden-description.js";

export const KAESO_DATE_PICKER_VARIANTS = {
  size: {
    sm: { classes: "h-32 px-12 ps-10 gap-6 text-body", description: "32px: toolbars and compact forms" },
    md: { classes: "h-36 px-16 ps-14 gap-8 text-body", description: "36px (default)" },
    lg: { classes: "h-40 px-18 ps-14 gap-8 text-body", description: "40px: for older code only" },
    xl: { classes: "h-48 px-22 ps-20 gap-8 text-body-lg", description: "48px: sign-in and setup forms" },
  },
} as const;
export const KAESO_DATE_PICKER_DEFAULT_VARIANTS = { size: "md" } as const;
type DatePickerSize = keyof typeof KAESO_DATE_PICKER_VARIANTS.size;

const CROSS: Record<DatePickerSize, string> = { sm: "end-2", md: "end-4", lg: "end-6", xl: "end-6" };

// The calendar picks the viewer's local midnight, so the day is named in the viewer's zone, not the format zone formatDate uses.
const formatPickedDay = (day: Date, { dateFormatter }: Formatters) => dateFormatter({ day: "numeric", month: "short", year: "numeric" })(day);

const datePopup = lazyModule(() => import("./date-popup.js"), { base: () => import.meta.url });
const rangePopup = lazyModule(() => import("./range-popup.js"), { base: () => import.meta.url });
const preloadDatePopup = () => preload(datePopup);
const preloadRangePopup = () => preload(rangePopup);

interface LoadedOpen {
  open: boolean;
  pending: boolean;
  setOpen: (open: boolean) => void;
}

function useLoadedOpen(popup: LazyModule<unknown>): LoadedOpen {
  const [wanted, setWanted] = useState(false);
  const [, arrived] = useReducer((n: number) => n + 1, 0);
  const loaded = !!popup.current();
  const pending = wanted && !loaded;
  useEffect(() => {
    if (!pending) return;
    let live = true;
    popup.load().then(
      () => live && arrived(),
      () => live && setWanted(false),
    );
    return () => {
      live = false;
    };
  }, [pending, popup]);
  const setOpen = useCallback((next: boolean) => setWanted((was) => (next && was && !popup.current() ? false : next)), [popup]);
  return { open: wanted && loaded, pending, setOpen };
}

interface TriggerButtonProps extends Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children"> {
  size: DatePickerSize;
  children: string;
  placeholder: boolean;
  invalid?: boolean | undefined;
  /** Why it is off; with it the button stays in the tab order, so the reason can be read. */
  reason?: string | undefined;
  controlProps?: object | undefined;
  force?: string | undefined;
  preload: () => void;
  pending: boolean;
  onCancel: () => void;
  labelled: boolean;
  "aria-label"?: string | undefined;
  "aria-labelledby"?: string | undefined;
}

const TriggerButton = forwardRef<HTMLButtonElement, TriggerButtonProps>(function TriggerButton(
  {
    size,
    children,
    placeholder,
    invalid,
    disabled,
    reason,
    id,
    controlProps,
    force,
    preload,
    pending,
    onCancel,
    labelled,
    "aria-label": ariaLabel,
    "aria-labelledby": labelledBy,
    className,
    ...rest
  },
  ref,
) {
  const valueId = useId();
  const [focused, setFocused] = useState(false);
  const spinning = useDelayedLoading(pending);
  // A natively disabled button that holds focus drops it to <body>; stay focusable until it blurs.
  const held = !!disabled && (focused || !!reason);
  const [cut, watchCut] = useCutOff();
  const tip = reason ? (labelled ? "" : reason) : cut ? children : "";
  const purpose = useHiddenDescription(labelledBy ? undefined : ariaLabel);
  const self = useRef<HTMLButtonElement | null>(null);
  const setRef = useCallback(
    (el: HTMLButtonElement | null) => {
      self.current = el;
      if (typeof ref === "function") ref(el);
      else if (ref) ref.current = el;
    },
    [ref],
  );
  useEffect(() => whenIdle(preload), [preload]);
  useEffect(() => {
    if (!pending) return;
    const doc = self.current?.ownerDocument ?? document;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopPropagation();
      onCancel();
    };
    const onPointerDown = (e: PointerEvent) => {
      if (!self.current?.contains(e.target as Node)) onCancel();
    };
    doc.addEventListener("keydown", onKeyDown, true);
    doc.addEventListener("pointerdown", onPointerDown, true);
    return () => {
      doc.removeEventListener("keydown", onKeyDown, true);
      doc.removeEventListener("pointerdown", onPointerDown, true);
    };
  }, [pending, onCancel]);
  const control = (controlProps ?? {}) as { "aria-describedby"?: string | undefined };
  const describedBy = joinIds(purpose.id, labelled && !labelledBy && valueId, control["aria-describedby"]);
  return (
    <>
      <Tooltip content={tip} disabled={!tip}>
        <button
          ref={setRef}
          type="button"
          {...rest}
          {...(pending ? { "aria-expanded": true, "data-popup-open": "" } : {})}
          onPointerEnter={(e) => {
            preload();
            rest.onPointerEnter?.(e);
          }}
          onFocus={(e) => {
            setFocused(true);
            preload();
            rest.onFocus?.(e);
          }}
          onClickCapture={(e) => {
            if (!held) return;
            e.preventDefault();
            e.stopPropagation();
          }}
          onBlur={(e) => {
            setFocused(false);
            if (pending && e.relatedTarget && !e.currentTarget.contains(e.relatedTarget)) onCancel();
            rest.onBlur?.(e);
          }}
          {...(held ? { "aria-disabled": true, "data-disabled": "" } : { disabled })}
          {...control}
          {...(labelledBy ? { "aria-labelledby": `${labelledBy} ${valueId}` } : {})}
          {...(describedBy ? { "aria-describedby": describedBy } : {})}
          {...(id ? { id } : {})}
          {...(invalid ? { "aria-invalid": true } : {})}
          {...(force ? { "data-force": force } : {})}
          className={cn(
            "group/date relative inline-flex min-w-0 cursor-pointer items-center rounded-pill whitespace-nowrap material-selector transition-control tap-target disabled:cursor-not-allowed",
            KAESO_DATE_PICKER_VARIANTS.size[size].classes,
            className,
          )}
        >
          {spinning ? (
            <Spinner className="text-fg-secondary" />
          ) : (
            <Icon icon={icons.calendar} size={INPUT_ICON_SIZE[size]} className={disabled ? "text-fg-disabled" : "text-fg-tertiary"} />
          )}
          <span
            id={valueId}
            ref={watchCut}
            className={cn("min-w-0 truncate text-start tabular", disabled ? "text-fg-disabled" : placeholder && "text-fg-tertiary")}
          >
            {children}
          </span>
        </button>
      </Tooltip>
      {purpose.node}
    </>
  );
});
TriggerButton.displayName = "TriggerButton";

interface CommonProps extends FieldWrapProps {
  placeholder?: string | undefined;
  size?: DatePickerSize | undefined;
  fullWidth?: boolean | undefined;
  clearable?: boolean | undefined;
  weekStartsOn?: CalendarProps["weekStartsOn"] | undefined;
  disabledDays?: ((date: Date) => boolean) | undefined;
  disabled?: boolean | undefined;
  disabledReason?: string | undefined;
  readOnly?: boolean | undefined;
  id?: string | undefined;
  className?: string | undefined;
  "aria-label"?: string | undefined;
  "aria-labelledby"?: string | undefined;
  "data-force"?: string | undefined;
}

interface PickerFieldProps {
  picker: CommonProps;
  /** What is chosen, in words; without it the placeholder shows. */
  shown: string | undefined;
  placeholder: string;
  popup: LoadedOpen;
  onOpenChange: (open: boolean) => void;
  preload: () => void;
  onClear: () => void;
  children: ReactNode;
}

/** The field both pickers open from: a button that shows what is chosen, and beside it the cross that takes it back. */
const PickerField = forwardRef<HTMLDivElement, PickerFieldProps>(function PickerField(
  { picker, shown, placeholder, popup, onOpenChange, preload, onClear, children },
  ref,
) {
  const { size = "md", fullWidth, id, label, error, optional } = picker;
  const { "aria-label": ariaLabel, "aria-labelledby": ariaLabelledBy, "data-force": force } = picker;
  const field = useField();
  const t = useUiText();
  const fc = useFieldControl(picker);
  const { disabled, reason } = fc;
  const { setOpen } = popup;
  const cancel = useCallback(() => setOpen(false), [setOpen]);
  const trigger = useRef<HTMLButtonElement>(null);
  const naming = { ...(ariaLabel ? { "aria-label": ariaLabel } : {}), ...(ariaLabelledBy ? { "aria-labelledby": ariaLabelledBy } : {}) };
  const read = picker.readOnly && !disabled;
  const clears = (picker.clearable ?? !!optional) && shown !== undefined && !disabled && !read;
  const control = (
    <div ref={ref} className={cn("relative", fullWidth ? "flex w-full" : "inline-flex max-w-full", fc.className)}>
      {read ? (
        <InputGroup size={size} leadingIcon readOnly invalid={!!error}>
          <Icon icon={icons.calendar} size={INPUT_ICON_SIZE[size]} className="text-fg-tertiary" />
          <InputGroup.Input
            readOnly
            value={shown ?? ""}
            placeholder="–"
            className="tabular"
            // As wide as what it shows, as the button is; an input is twenty letters wide by itself.
            {...(fullWidth ? {} : { size: shown?.length || 1 })}
            {...fc.controlProps}
            {...(id ? { id } : {})}
            {...naming}
          />
        </InputGroup>
      ) : (
        <PopoverRoot open={popup.open} onOpenChange={onOpenChange}>
          <PopoverTrigger>
            <TriggerButton
              ref={trigger}
              size={size}
              placeholder={shown === undefined}
              invalid={!!error}
              disabled={disabled}
              reason={reason}
              id={id}
              controlProps={fc.controlProps}
              force={force}
              preload={preload}
              pending={popup.pending}
              onCancel={cancel}
              labelled={!!(label || field)}
              className={cn(fullWidth && "w-full", clears && "pe-36")}
              {...naming}
            >
              {shown ?? placeholder}
            </TriggerButton>
          </PopoverTrigger>
          {children}
        </PopoverRoot>
      )}
      {clears && (
        <button
          type="button"
          aria-label={t("combobox.clear", "Clear")}
          className={cn(END_BUTTON, "absolute top-1/2 -translate-y-1/2 focus-ring-inset", CROSS[size])}
          onClick={() => {
            cancel();
            onClear();
            trigger.current?.focus();
          }}
        >
          <Icon icon={icons.close} size="sm" />
        </button>
      )}
    </div>
  );
  return fc.wrap(control);
});
PickerField.displayName = "PickerField";

export interface DatePickerProps extends CommonProps {
  value?: Date | null | undefined;
  defaultValue?: Date | null | undefined;
  onValueChange?: ((value: Date | null) => void) | undefined;
}

export const DatePicker = forwardRef<HTMLDivElement, DatePickerProps>(function DatePicker(props, ref) {
  const { value, defaultValue = null, onValueChange, placeholder, weekStartsOn = 1, disabledDays, clearable = !!props.optional } = props;
  const t = useUiText();
  const f = useFormatters();
  const [date, setDate] = useControllable<Date | null>(value, defaultValue, onValueChange);
  const popup = useLoadedOpen(datePopup);
  // Each opening shows the chosen day's month, not the one somebody last looked at.
  const [opening, setOpening] = useState(0);
  const open = (next: boolean) => {
    if (next && !popup.open) setOpening((n) => n + 1);
    popup.setOpen(next);
  };
  const DatePopup = datePopup.current()?.DatePopup;
  return (
    <PickerField
      ref={ref}
      picker={props}
      shown={date ? formatPickedDay(date, f) : undefined}
      placeholder={placeholder ?? t("datePicker.chooseDate", "Choose a date")}
      popup={popup}
      onOpenChange={open}
      preload={preloadDatePopup}
      onClear={() => setDate(null)}
    >
      {DatePopup && (
        <DatePopup
          key={opening}
          date={date}
          onDateChange={setDate}
          onClose={() => popup.setOpen(false)}
          clearable={clearable}
          weekStartsOn={weekStartsOn}
          disabledDays={disabledDays}
        />
      )}
    </PickerField>
  );
});
DatePicker.displayName = "DatePicker";

export interface DateRangePreset {
  id?: string | undefined;
  label: string;
  range: () => DateRange;
}

const day = 86_400_000;
const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate());
function rangePresets(t: UiText): DateRangePreset[] {
  return [
    { id: "Last 24 hours", label: t("datePicker.last24Hours", "Last 24 hours"), range: () => ({ from: new Date(Date.now() - day), to: new Date() }) },
    { id: "Last 7 days", label: t("datePicker.last7Days", "Last 7 days"), range: () => ({ from: startOfDay(new Date(Date.now() - 6 * day)), to: new Date() }) },
    {
      id: "Last 30 days",
      label: t("datePicker.last30Days", "Last 30 days"),
      range: () => ({ from: startOfDay(new Date(Date.now() - 29 * day)), to: new Date() }),
    },
    {
      id: "This month",
      label: t("datePicker.thisMonth", "This month"),
      range: () => ({ from: new Date(new Date().getFullYear(), new Date().getMonth(), 1), to: new Date() }),
    },
    {
      id: "Last month",
      label: t("datePicker.lastMonth", "Last month"),
      range: () => {
        const n = new Date();
        return { from: new Date(n.getFullYear(), n.getMonth() - 1, 1), to: new Date(n.getFullYear(), n.getMonth(), 0) };
      },
    },
  ];
}
export const DEFAULT_RANGE_PRESETS: DateRangePreset[] = rangePresets(englishText);
const presetId = (p: DateRangePreset) => p.id ?? p.label;
const presetIdOf = (p: DateRangePreset | undefined) => (p ? presetId(p) : null);

export interface DateRangePickerProps extends CommonProps {
  value?: DateRange | null | undefined;
  defaultValue?: DateRange | null | undefined;
  onValueChange?: ((value: DateRange | null, details: { preset: string | null }) => void) | undefined;
  presets?: DateRangePreset[] | undefined;
  preset?: string | null | undefined;
}

const rangeDays = (r: DateRange | null | undefined) => `${r?.from?.toDateString()}/${r?.to?.toDateString()}`;

// Days of this year go without it, as everywhere; days of another would read as this year's, so they name it once, where the language does.
function formatPickedRange({ from, to }: DateRange, f: Formatters): string | undefined {
  if (!from) return undefined;
  if (!to) return formatPickedDay(from, f);
  if (from.getFullYear() !== to.getFullYear() || to.getFullYear() === new Date().getFullYear()) return f.formatDateRange(from, to);
  const last = formatPickedDay(to, f);
  if (from.toDateString() === to.toDateString()) return last;
  const short = f.dateFormatter({ day: "numeric", month: "short" });
  return /^\d{4}/.test(last) ? `${formatPickedDay(from, f)} – ${short(to)}` : `${short(from)} – ${last}`;
}

export const DateRangePicker = forwardRef<HTMLDivElement, DateRangePickerProps>(function DateRangePicker(props, ref) {
  const { value, defaultValue = null, onValueChange, placeholder, weekStartsOn = 1, disabledDays, presets: presetsProp, preset: presetProp } = props;
  const t = useUiText();
  const f = useFormatters();
  const defaults = useMemo(() => rangePresets(t), [t]);
  const presets = presetsProp ?? defaults;
  const [inner, setInner] = useState<DateRange | null>(defaultValue);
  const range = value !== undefined ? value : inner;
  const [picked, setPicked] = useState<string | null>(null);
  const days = rangeDays(range);
  const preset = presetProp !== undefined ? presetProp : presetIdOf(presets.find((p) => presetId(p) === picked && rangeDays(p.range()) === days));
  const popup = useLoadedOpen(rangePopup);
  const { open, setOpen } = popup;
  const [opening, setOpening] = useState(0);
  const openRange = useCallback(
    (next: boolean) => {
      if (next && !open) setOpening((n) => n + 1);
      setOpen(next);
    },
    [open, setOpen],
  );
  const RangePopup = rangePopup.current()?.RangePopup;
  const presetName = preset === null ? undefined : (presets.find((p) => presetId(p) === preset)?.label ?? preset);
  const pick = (next: DateRange | null, from: string | null) => {
    if (value === undefined) setInner(next);
    setPicked(from);
    onValueChange?.(next, { preset: from });
    setOpen(false);
  };
  return (
    <PickerField
      ref={ref}
      picker={props}
      shown={presetName ?? (range ? formatPickedRange(range, f) : undefined)}
      placeholder={placeholder ?? t("datePicker.chooseRange", "Choose a date range")}
      popup={popup}
      onOpenChange={openRange}
      preload={preloadRangePopup}
      onClear={() => pick(null, null)}
    >
      {RangePopup && (
        <RangePopup
          key={opening}
          range={range}
          preset={preset}
          presets={presets}
          onPick={pick}
          onClose={() => setOpen(false)}
          weekStartsOn={weekStartsOn}
          disabledDays={disabledDays}
        />
      )}
    </PickerField>
  );
});
DateRangePicker.displayName = "DateRangePicker";

export type { DateRange };
