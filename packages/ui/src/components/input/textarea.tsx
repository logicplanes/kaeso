import { forwardRef, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type TextareaHTMLAttributes } from "react";
import { cn } from "../../utils/cn.js";
import { warnStylingClassName } from "../../utils/dev.js";
import { holdDefault } from "../../utils/held-default.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { nextFrame, observeResize } from "../../utils/observe-resize.js";
import { markFadeY } from "../../hooks/use-scroll-fade.js";
import { useUiText } from "../../i18n/context.js";
import { useFormatters } from "../../i18n/formatters.js";
import { useFieldControl, type FieldWrapProps } from "../field/use-field-control.js";

export const KAESO_TEXTAREA_VARIANTS = {
  size: {
    sm: { classes: "px-12 py-6", description: "Beside fields of 32px: panels and compact forms" },
    md: { classes: "px-16 py-8", description: "Beside fields of 36px: forms and dialogs (default)" },
  },
  resize: {
    auto: { classes: "resize-none", description: "Grows with its content to 8 lines, then scrolls (default)" },
    vertical: { classes: "min-h-32 resize-y rounded-none me-4 mb-4", description: "People can drag it taller" },
  },
} as const;
export const KAESO_TEXTAREA_DEFAULT_VARIANTS = { size: "md", resize: "auto" } as const;

/** From here on the room that is left is worth saying: a browser stops taking letters at the limit without a word. */
const NEARLY_FULL = 0.8;

export interface TextareaProps extends TextareaHTMLAttributes<HTMLTextAreaElement>, FieldWrapProps {
  size?: keyof typeof KAESO_TEXTAREA_VARIANTS.size | undefined;
  resize?: keyof typeof KAESO_TEXTAREA_VARIANTS.resize | undefined;
  maxRows?: number | undefined;
  invalid?: boolean | undefined;
  mono?: boolean | undefined;
  "data-force"?: string | undefined;
}

export const Textarea = forwardRef<HTMLTextAreaElement, TextareaProps>(function Textarea(props, ref) {
  const {
    size = "md",
    resize = "auto",
    rows = 3,
    maxRows = 8,
    invalid,
    mono,
    label: _label,
    description: _description,
    error,
    optional: _optional,
    required,
    layout: _layout,
    className,
    id,
    disabled: _disabled,
    onChange,
    "data-force": force,
    ...rest
  } = props;
  warnStylingClassName("Textarea", className);
  const { value, defaultValue, maxLength } = rest;
  // Near its limit it says so under itself, also without a label.
  const fc = useFieldControl(maxLength === undefined ? props : { ...props, error });
  const { disabled } = fc;
  const box = useRef<HTMLTextAreaElement>(null);
  const refs = useMemo(() => mergeRefs(box, ref), [ref]);
  const [typed, setTyped] = useState(String(defaultValue ?? "").length);
  const most = Math.max(rows, maxRows);
  const measure = useCallback(() => {
    const el = box.current;
    if (!el) return;
    if (resize === "auto") {
      const { lineHeight, paddingTop, paddingBottom } = getComputedStyle(el);
      el.style.height = "auto";
      // A hidden textarea (a later step of a StepDialog, a closed tab) measures 0; keep its rows until it shows.
      if (el.scrollHeight)
        el.style.height = `${Math.min(el.scrollHeight, most * (parseFloat(lineHeight) || 20) + (parseFloat(paddingTop) || 0) + (parseFloat(paddingBottom) || 0))}px`;
    }
    markFadeY(el);
  }, [most, resize]);
  useLayoutEffect(measure, [measure, value]);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const fade = () => markFadeY(el);
    el.addEventListener("scroll", fade, { passive: true });
    const stop = observeResize([el], measure);
    return () => {
      el.removeEventListener("scroll", fade);
      stop();
    };
  }, [measure]);
  useLayoutEffect(() => {
    const el = box.current;
    return el
      ? holdDefault(el, () =>
          nextFrame(() => {
            setTyped(el.value.length);
            measure();
          }),
        )
      : undefined;
  }, [measure]);
  const control = (
    <div
      className={cn("flex w-full min-w-0 cursor-text rounded-field material-field transition-control", disabled && "cursor-not-allowed", fc.className)}
      {...(disabled ? { "data-disabled": "" } : {})}
      {...(force ? { "data-force": force } : {})}
    >
      <textarea
        ref={refs}
        rows={rows}
        disabled={disabled}
        required={required}
        {...(mono ? { spellCheck: false, autoCorrect: "off", autoCapitalize: "off" } : {})}
        className={cn(
          "block w-full min-w-0 rounded-field bg-transparent text-body text-inherit outline-none placeholder:text-fg-tertiary scrollbar-quiet scroll-fade-y disabled:cursor-not-allowed",
          mono && "mono text-small",
          KAESO_TEXTAREA_VARIANTS.size[size].classes,
          KAESO_TEXTAREA_VARIANTS.resize[resize].classes,
        )}
        {...(id ? { id } : {})}
        {...fc.controlProps}
        {...(invalid || error ? { "aria-invalid": true } : {})}
        {...rest}
        onChange={(e) => {
          if (value === undefined) {
            setTyped(e.target.value.length);
            measure();
          }
          onChange?.(e);
        }}
      />
    </div>
  );
  return fc.wrap(
    <>
      {control}
      {maxLength !== undefined && <Room length={value === undefined ? typed : String(value).length} max={maxLength} />}
    </>,
  );
});
Textarea.displayName = "Textarea";

/** How much of the room is taken, once it is nearly full; read out only when nothing more fits. */
function Room({ length, max }: { length: number; max: number }) {
  const t = useUiText();
  const { formatNumber } = useFormatters();
  const text = t("textarea.room", "{count} of {max} characters", { count: formatNumber(length), max: formatNumber(max) });
  return (
    <>
      {length >= max * NEARLY_FULL && <p className="text-small tabular text-fg-secondary">{text}</p>}
      <span role="status" className="sr-only">
        {length >= max ? text : ""}
      </span>
    </>
  );
}
