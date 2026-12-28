import { forwardRef, useEffect, useLayoutEffect, useMemo, useRef, useState, type ChangeEvent, type FocusEvent, type KeyboardEvent } from "react";
import { Input, type InputProps } from "./input.js";
import { Button, type CircleButtonProps } from "../button/button.js";
import { icons } from "../../icons/vocabulary.js";
import { addDecimal, compareDecimal, decimalSeparators, groupDecimal, isDecimal, localizeDecimal, readDecimal, tidyDecimal } from "./decimal.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { useLocale, useUiText } from "../../i18n/context.js";

export const KAESO_NUMBER_INPUT_VARIANTS = {
  align: {
    end: { classes: "text-end", description: "End-aligned tabular digits (default)" },
    start: { classes: "text-start", description: "Start-aligned, beside its prefix (default with one)" },
  },
} as const;
export const KAESO_NUMBER_INPUT_DEFAULT_VARIANTS = { align: "end" } as const;

export interface NumberInputProps extends Omit<
  InputProps,
  "type" | "value" | "defaultValue" | "onChange" | "min" | "max" | "step" | "shortcut" | "onClear" | "secret" | "defaultRevealed"
> {
  value?: string | undefined;
  defaultValue?: string | undefined;
  onValueChange?: ((value: string) => void) | undefined;
  unit?: string | undefined;
  step?: string | undefined;
  min?: string | undefined;
  max?: string | undefined;
  hideStepper?: boolean | undefined;
  integer?: boolean | undefined;
  loneMark?: "decimal" | "thousands" | undefined;
  align?: keyof typeof KAESO_NUMBER_INPUT_VARIANTS.align | undefined;
}

const HOLD_MS = 400;
const REPEAT_MS = 60;

/** One step at a press, and more while it is held. It never takes the focus: a mouse puts it into the field, a finger leaves the keyboard as it is. */
function StepButton({ onStep, onMouse, ...props }: Omit<CircleButtonProps, "onClick"> & { onStep: () => boolean; onMouse: () => void }) {
  const step = useRef(onStep);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const stepped = useRef(false);
  useLayoutEffect(() => void (step.current = onStep));
  const stop = () => clearTimeout(timer.current);
  useEffect(() => stop, []);
  const again = () => {
    stepped.current = true;
    if (step.current()) timer.current = setTimeout(again, REPEAT_MS);
  };
  return (
    <Button
      tooltip={false}
      variant="quiet"
      tabIndex={-1}
      className="coarse:w-44"
      {...props}
      onMouseDown={(e) => e.preventDefault()}
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        stop();
        // A finger may be about to scroll, so its step comes with the click.
        stepped.current = e.pointerType === "mouse";
        if (stepped.current) {
          onMouse();
          onStep();
        }
        timer.current = setTimeout(again, HOLD_MS);
      }}
      onPointerUp={stop}
      onPointerLeave={stop}
      onPointerCancel={stop}
      onContextMenu={stop}
      onClick={(e) => {
        // A click without a press, detail 0, comes from a screen reader or a script.
        if (!stepped.current || e.detail === 0) onStep();
        stepped.current = false;
      }}
    />
  );
}

export const NumberInput = forwardRef<HTMLInputElement, NumberInputProps>(function NumberInput(
  {
    value,
    defaultValue = "",
    onValueChange,
    unit,
    step = "1",
    min,
    max,
    hideStepper,
    integer,
    loneMark,
    align,
    onBlur,
    onFocus,
    onKeyDown,
    className,
    disabled,
    readOnly,
    maxLength,
    ...props
  },
  ref,
) {
  const t = useUiText();
  const locale = useLocale();
  const seps = useMemo(() => decimalSeparators(locale), [locale]);
  const [inner, setInner] = useState(defaultValue);
  const [focused, setFocused] = useState(false);
  const [typed, setTyped] = useState<string | null>(null);
  /** A value whose one mark was taken for thousands: with its decimals it can't be read as the other. */
  const [spelled, setSpelled] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const refs = useMemo(() => mergeRefs(input, ref), [ref]);
  const selected = useRef<[number, number] | null>(null);
  const controlled = value !== undefined;
  const raw = controlled ? value : inner;
  const live = !disabled && !readOnly;
  const set = (v: string) => {
    if (!controlled) setInner(v);
    onValueChange?.(v);
  };
  const clamp = (v: string) => {
    if (v === "") return v;
    if (min !== undefined && compareDecimal(v, min) < 0) return min;
    if (max !== undefined && compareDecimal(v, max) > 0) return max;
    return v;
  };
  const stepBy = (dir: 1 | -1, times = 1): boolean => {
    let next = raw || "0";
    for (let i = 0; i < times; i++) next = addDecimal(next, dir === 1 ? step : `-${step}`);
    next = clamp(next);
    if (next === raw) return false;
    set(next);
    return true;
  };
  const plain = localizeDecimal(raw, seps);
  const left = spelled === raw && !raw.includes(".") ? `${raw}.${"0".repeat(step.split(".")[1]?.length || 1)}` : raw;
  const display = !focused ? (integer && raw.length < 5 ? raw : groupDecimal(left, seps)) : typed !== null && readDecimal(typed, seps) === raw ? typed : plain;
  // Taking the thousands marks out on focus would lose what Tab selected, and the next digit would join the old number.
  useLayoutEffect(() => {
    if (focused && selected.current) input.current?.setSelectionRange(...selected.current);
    selected.current = null;
  }, [focused]);
  const atLimit = (dir: 1 | -1) => {
    const limit = dir === 1 ? max : min;
    return limit !== undefined && isDecimal(raw) && raw !== "" && raw !== "-" && compareDecimal(raw, limit) * dir >= 0;
  };
  const stepButton = (dir: 1 | -1) => (
    <StepButton
      size={props.size === "xl" ? "md" : props.size === "sm" ? "xs" : "sm"}
      icon={dir === 1 ? icons.add : icons.minus}
      aria-label={dir === 1 ? t("numberInput.increase", "Increase") : t("numberInput.decrease", "Decrease")}
      onStep={() => stepBy(dir)}
      onMouse={() => input.current?.focus()}
      // Switched off for real, it would take the focus out of the field with the press after the last step.
      {...(atLimit(dir) ? { "aria-disabled": true } : {})}
    />
  );
  const stepper = !hideStepper && live && (
    <span className="flex shrink-0 items-center">
      {stepButton(-1)}
      {stepButton(1)}
    </span>
  );
  const numeric = raw !== "" && raw !== "-" ? Number(raw) : undefined;
  return (
    <Input
      ref={refs}
      type="text"
      role="spinbutton"
      {...(numeric !== undefined && Number.isFinite(numeric) ? { "aria-valuenow": numeric, "aria-valuetext": unit ? `${display} ${unit}` : display } : {})}
      {...(min !== undefined ? { "aria-valuemin": Number(min) } : {})}
      {...(max !== undefined ? { "aria-valuemax": Number(max) } : {})}
      inputMode={integer ? "numeric" : "decimal"}
      autoComplete="off"
      spellCheck={false}
      value={display}
      disabled={disabled}
      readOnly={readOnly}
      className={className}
      suffix={unit}
      trailing={stepper || undefined}
      onChange={(e: ChangeEvent<HTMLInputElement>) => {
        const field = e.target;
        const v = readDecimal(field.value, seps, integer || loneMark === "thousands" ? "group" : loneMark && "decimal");
        // The marks of a pasted number don't count: cut to its length, 1,000,000 would be read as another one.
        const long = !!maxLength && !!v && v.replace(/\D/g, "").length > maxLength;
        if (v === null || long || (integer && v.includes(".")) || (v.startsWith("-") && min !== undefined && !min.startsWith("-"))) {
          const caret = Math.max(0, (field.selectionStart ?? 0) - Math.max(0, field.value.length - display.length));
          field.value = display;
          field.setSelectionRange(caret, caret);
          return;
        }
        setTyped(/^[-\d.,]*$/.test(field.value) ? field.value : null);
        setSpelled(!integer && !loneMark && !v.includes(".") && field.value.match(/[.,]/g)?.length === 1 ? v : null);
        set(v);
      }}
      onFocus={(e: FocusEvent<HTMLInputElement>) => {
        const { value: shown, selectionStart, selectionEnd } = e.currentTarget;
        const marks = shown.length - plain.length;
        if (marks > 0 && selectionStart !== null && selectionEnd !== null) {
          const at = (n: number) => n - (shown.slice(0, n).split(seps.group).length - 1);
          selected.current = [at(selectionStart), at(selectionEnd)];
        }
        setFocused(true);
        onFocus?.(e);
      }}
      onBlur={(e: FocusEvent<HTMLInputElement>) => {
        setFocused(false);
        setTyped(null);
        const tidy = clamp(tidyDecimal(raw));
        if (live && raw !== tidy) set(tidy);
        onBlur?.(e);
      }}
      onKeyDown={(e: KeyboardEvent<HTMLInputElement>) => {
        const dir = e.key === "ArrowUp" || e.key === "PageUp" ? 1 : e.key === "ArrowDown" || e.key === "PageDown" ? -1 : 0;
        if (dir && live && !e.altKey && !e.ctrlKey && !e.metaKey && !e.nativeEvent.isComposing) {
          e.preventDefault();
          stepBy(dir, e.shiftKey || e.key.startsWith("Page") ? 10 : 1);
        }
        onKeyDown?.(e);
      }}
      align={align ?? (props.prefix ? "start" : KAESO_NUMBER_INPUT_DEFAULT_VARIANTS.align)}
      {...props}
    />
  );
});
NumberInput.displayName = "NumberInput";
