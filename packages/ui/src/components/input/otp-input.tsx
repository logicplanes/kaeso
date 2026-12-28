import { forwardRef, useLayoutEffect, useMemo, useRef, useState, type InputHTMLAttributes, type KeyboardEvent } from "react";
import { cn } from "../../utils/cn.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { useField } from "../field/field.js";
import { useFieldControl, type FieldWrapProps } from "../field/use-field-control.js";
import { useDelayedLoading } from "../../hooks/use-delayed-loading.js";
import { useUiText } from "../../i18n/context.js";

export const KAESO_OTP_INPUT_VARIANTS = {
  size: {
    md: { classes: "h-48 text-title", description: "48px high, as tall as an xl input and button (default)" },
    sm: { classes: "h-40 text-title-sm", description: "40px high" },
  },
} as const;
export const KAESO_OTP_INPUT_DEFAULT_VARIANTS = { size: "md" } as const;

export interface OTPInputProps
  extends Omit<InputHTMLAttributes<HTMLInputElement>, "value" | "defaultValue" | "onChange" | "size" | "maxLength">, FieldWrapProps {
  length?: number | undefined;
  value?: string | undefined;
  defaultValue?: string | undefined;
  onValueChange?: ((value: string) => void) | undefined;
  onComplete?: ((value: string) => void) | undefined;
  invalid?: boolean | undefined;
  loading?: boolean | undefined;
  /** @deprecated The next minor release removes it; leave it out, the field is as tall as an `xl` input. */
  size?: keyof typeof KAESO_OTP_INPUT_VARIANTS.size | undefined;
  "data-force"?: string | undefined;
}

/** The digits of a text, also those an input method for Chinese or Japanese writes in full width. */
const digitsOf = (text: string) => text.normalize("NFKC").replace(/\D/g, "");

/** The code in a text somebody copied: the digits that stand together, before all others in it. */
function codeIn(text: string, length: number): string {
  const plain = text.normalize("NFKC");
  const find = (between: string) => new RegExp(`(?:^|\\D)(\\d(?:${between}\\d){${length - 1}})(?!\\d)`).exec(plain)?.[1];
  return digitsOf(find("") ?? find("[\\s-]?") ?? plain);
}

export const OTPInput = forwardRef<HTMLInputElement, OTPInputProps>(function OTPInput(props, ref) {
  const {
    length = 6,
    value,
    defaultValue = "",
    onValueChange,
    onComplete,
    invalid,
    loading = false,
    size = "md",
    label,
    description: _description,
    error,
    optional: _optional,
    required,
    layout: _layout,
    disabled: _disabled,
    readOnly,
    className: _className,
    id,
    "aria-label": ariaLabel,
    "data-force": force,
    onFocus,
    onBlur,
    onKeyDown,
    onPaste,
    onClick,
    onSelect,
    ...rest
  } = props;
  const field = useField();
  const fc = useFieldControl(props);
  const { disabled } = fc;
  const t = useUiText();
  // The button beside it has the spinner: the code itself shows that it is being looked at.
  const checking = useDelayedLoading(loading);
  const wrong = !!(invalid || error || field?.invalid);
  const still = !!(disabled || readOnly || loading);
  const [inner, setInner] = useState(defaultValue);
  const [focused, setFocused] = useState(false);
  const current = (value ?? inner).slice(0, length);
  const [[from, to], setMarked] = useState([current.length, current.length]);
  const input = useRef<HTMLInputElement>(null);
  const refs = useMemo(() => mergeRefs(input, ref), [ref]);
  const places = useRef<(HTMLElement | null)[]>([]);
  const [edit, setEdit] = useState<{ at: number; before: boolean } | null>(null);
  const refused = wrong && !still;
  const seen = useRef({ current, edit, refused });

  /** Takes the digits and goes to the one at `at`, or stands before it where one was taken out: what comes next is put in there. */
  const set = (digits: string, at: number, { before = false, again = false } = {}) => {
    const code = digits.slice(0, length);
    setEdit({ at, before });
    if (code !== current) {
      if (value === undefined) setInner(code);
      onValueChange?.(code);
    } else if (!again) return;
    if (code.length === length) onComplete?.(code);
  };
  const mark = (start: number, end: number) => {
    input.current?.setSelectionRange(start, end);
    setMarked([start, end]);
  };
  /** Goes to a digit, which the next one typed replaces; after the last digit there is only the cursor. */
  const goTo = (i: number) => {
    const at = Math.max(0, Math.min(i, current.length));
    mark(at, Math.min(at + 1, current.length));
  };
  useLayoutEffect(() => {
    const el = input.current;
    const was = seen.current;
    seen.current = { current, edit, refused };
    if (!el || document.activeElement !== el) return;
    // A refused code that stays is typed over as a whole, without taking out its digits first.
    if (refused && !was.refused) mark(0, current.length);
    else if (edit && edit !== was.edit) {
      if (edit.before) mark(edit.at, edit.at);
      else goTo(edit.at);
    } else if (current !== was.current) mark(el.selectionStart ?? 0, el.selectionEnd ?? 0);
  });

  const active = (focused || !!force?.includes("focus")) && !disabled && !loading;
  const cursor = !readOnly && <span className="h-20 w-1 animate-caret bg-fg forced-line" />;
  const box = (
    <div
      dir="ltr"
      className={cn(
        "relative flex w-full max-w-auth items-center justify-center gap-4 rounded-pill px-40 font-semibold tabular material-field transition-control",
        KAESO_OTP_INPUT_VARIANTS.size[size].classes,
        fc.className,
      )}
      {...(wrong ? { "data-invalid": "" } : {})}
      {...(disabled ? { "data-disabled": "" } : {})}
      {...(readOnly ? { "data-readonly": "" } : {})}
      {...(force ? { "data-force": force } : {})}
    >
      {Array.from({ length }, (_, i) => (
        <span
          key={i}
          ref={(el) => {
            places.current[i] = el;
          }}
          aria-hidden
          className={cn(
            "relative flex h-32 w-36 min-w-0 items-center justify-center rounded-item data-selected:bg-fill-2",
            length > 4 && i * 2 + 2 === length && "mr-8",
            checking && "animate-pulse-quiet reduced:text-fg-secondary",
          )}
          {...(active && i >= from && i < to ? { "data-selected": "" } : {})}
        >
          {current[i] ?? ((active && i === from && cursor) || <span className="font-regular text-fg-tertiary">–</span>)}
          {active && from === to && i < current.length && (from === i || (from === length && i === length - 1)) && (
            <span className={cn("absolute inset-y-0 flex items-center", from === i ? "start-0" : "end-0")}>{cursor}</span>
          )}
        </span>
      ))}
      <input
        {...(id ? { id } : {})}
        {...fc.controlProps}
        type="text"
        inputMode="numeric"
        autoComplete="one-time-code"
        pattern="\d*"
        {...rest}
        ref={refs}
        value={current}
        disabled={disabled}
        readOnly={readOnly}
        required={required}
        aria-label={ariaLabel ?? (field || label ? undefined : t("otpInput.label", "Verification code"))}
        {...(wrong ? { "aria-invalid": true } : {})}
        {...(loading ? { "aria-busy": true } : {})}
        onChange={(e) => {
          const { value: typed, selectionStart } = e.target;
          const { data } = e.nativeEvent as InputEvent;
          if (loading || (data && !digitsOf(data))) return set(current, from);
          const digits = digitsOf(typed);
          set(digits, digitsOf(typed.slice(0, selectionStart ?? typed.length)).length, { before: digits.length < current.length });
        }}
        onInput={(e) => {
          // A digit typed over the same one changes nothing, and yet it was typed.
          if (e.currentTarget.value === current) goTo(e.currentTarget.selectionStart ?? length);
        }}
        onPaste={(e) => {
          e.preventDefault();
          const digits = codeIn(e.clipboardData.getData("text"), length);
          const { selectionStart, selectionEnd } = e.currentTarget;
          const start = selectionStart ?? current.length;
          if (digits && !still) {
            if (digits.length >= length) set(digits, length, { again: true });
            else set(current.slice(0, start) + digits + current.slice(selectionEnd ?? start), start + digits.length);
          }
          onPaste?.(e);
        }}
        onKeyDown={(e: KeyboardEvent<HTMLInputElement>) => {
          const several = to - from > 1;
          const at = { ArrowLeft: several ? from : from - 1, ArrowRight: several ? to : from + 1, Home: 0, End: length }[e.key];
          if (at !== undefined && !e.shiftKey && !e.metaKey && !e.ctrlKey && !e.altKey) {
            e.preventDefault();
            goTo(at);
          }
          onKeyDown?.(e);
        }}
        onClick={(e) => {
          const hit = places.current.findIndex((el) => {
            const r = el?.getBoundingClientRect();
            return !!r && r.width > 0 && e.clientX <= r.right + 2;
          });
          if (readOnly || e.detail > 1) mark(0, current.length);
          else goTo(hit < 0 ? length : hit);
          onClick?.(e);
        }}
        onSelect={(e) => {
          setMarked([e.currentTarget.selectionStart ?? 0, e.currentTarget.selectionEnd ?? 0]);
          onSelect?.(e);
        }}
        onFocus={(e) => {
          setFocused(true);
          onFocus?.(e);
          mark(current.length === length ? 0 : current.length, current.length);
        }}
        onBlur={(e) => {
          setFocused(false);
          onBlur?.(e);
        }}
        className="absolute inset-0 cursor-text rounded-pill opacity-0 disabled:cursor-not-allowed"
      />
    </div>
  );
  return fc.wrap(box);
});
OTPInput.displayName = "OTPInput";
