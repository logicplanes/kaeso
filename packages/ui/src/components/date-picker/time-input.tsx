import type * as React from "react";
import { forwardRef, useRef, useState, type ClipboardEvent, type KeyboardEvent } from "react";
import { cn } from "../../utils/cn.js";
import { useControllable } from "../../utils/use-controllable.js";
import { useField } from "../field/field.js";
import { useFieldControl, type FieldWrapProps } from "../field/use-field-control.js";
import { InputGroup, KAESO_INPUT_GROUP_VARIANTS, type InputSize } from "../input/input-group.js";
import { Icon } from "../icon/icon.js";
import { icons } from "../../icons/vocabulary.js";
import { useUiText } from "../../i18n/context.js";

export const KAESO_TIME_INPUT_VARIANTS = {
  size: KAESO_INPUT_GROUP_VARIANTS.size,
} as const;
export const KAESO_TIME_INPUT_DEFAULT_VARIANTS = { size: "md" } as const;

export interface TimeInputProps extends FieldWrapProps {
  value?: string | undefined;
  defaultValue?: string | undefined;
  onValueChange?: ((value: string) => void) | undefined;
  size?: InputSize | undefined;
  disabled?: boolean | undefined;
  readOnly?: boolean | undefined;
  utc?: boolean | undefined;
  id?: string | undefined;
  className?: string | undefined;
  "aria-label"?: string | undefined;
  "data-force"?: string | undefined;
}

const pad = (n: number) => String(n).padStart(2, "0");

export const TimeInput = forwardRef<HTMLDivElement, TimeInputProps>(function TimeInput(props, ref) {
  const { value, defaultValue = "09:00", onValueChange, size = "md", readOnly, utc, id, label, error, "aria-label": ariaLabel, "data-force": force } = props;
  const field = useField();
  const fc = useFieldControl(props);
  const { disabled } = fc;
  const t = useUiText();
  const labelId = field ? field.labelId : label && fc.wrapId ? `${fc.wrapId}-label` : undefined;
  const [time, setTime] = useControllable(value, defaultValue, onValueChange);
  const [draft, setDraftState] = useState<{ h?: string | undefined; m?: string | undefined }>({});
  const pending = useRef(draft);
  const setDraft = (next: { h?: string | undefined; m?: string | undefined }) => {
    pending.current = next;
    setDraftState(next);
  };
  const [h = "00", m = "00"] = time.split(":");
  const hours = useRef<HTMLInputElement>(null);
  const minutes = useRef<HTMLInputElement>(null);
  const shown = (part: "h" | "m") => pending.current[part] ?? (part === "h" ? h : m);
  const set = (hh: number, mm: number) => {
    setDraft({});
    const next = `${pad(((hh % 24) + 24) % 24)}:${pad(((mm % 60) + 60) % 60)}`;
    if (next !== time) setTime(next);
  };
  const commit = (part: "h" | "m", v: string) => {
    const n = Number(v || 0);
    if (part === "h") set(Math.min(23, n), Number(shown("m") || 0));
    else set(Number(shown("h") || 0), Math.min(59, n));
  };
  const seg = (part: "h" | "m") => ({
    inputMode: "numeric" as const,
    maxLength: 2,
    disabled,
    readOnly,
    value: draft[part] ?? (part === "h" ? h : m),
    onFocus: (e: React.FocusEvent<HTMLInputElement>) => e.target.select(),
    onKeyDown: (e: KeyboardEvent<HTMLInputElement>) => {
      const { selectionStart: from, selectionEnd: to, value: text } = e.currentTarget;
      const go = (el: HTMLInputElement | null) => {
        e.preventDefault();
        el?.focus();
      };
      if (part === "h" && e.key === "ArrowRight" && to === text.length) return go(minutes.current);
      if (part === "m" && (e.key === "ArrowLeft" ? from === 0 : e.key === "Backspace" && !text)) return go(hours.current);
      if (readOnly) return;
      const waits = pending.current[part];
      if (e.key === "Enter" && waits !== undefined) {
        // One digit still waits for its second: Enter takes it, and the next one is the form's.
        e.preventDefault();
        e.stopPropagation();
        if (waits) commit(part, waits);
        else setDraft({ ...pending.current, [part]: undefined });
        return;
      }
      const d = e.key === "ArrowUp" ? 1 : e.key === "ArrowDown" ? -1 : 0;
      if (d) {
        e.preventDefault();
        const hh = Number(shown("h") || 0);
        const mm = Number(shown("m") || 0);
        if (part === "h") set(hh + d, mm);
        else {
          const total = (((hh * 60 + mm + d) % 1440) + 1440) % 1440;
          set(Math.floor(total / 60), total % 60);
        }
      } else if (e.key.length === 1 && /\D/.test(e.key) && !e.ctrlKey && !e.metaKey && !e.altKey) {
        // "7:45" and "7.45" are typed as they are written; every other sign is none of a time's.
        e.preventDefault();
        if (part === "h" && /[:.,h ]/.test(e.key) && pending.current.h) minutes.current?.focus();
      }
    },
    onPaste: (e: ClipboardEvent<HTMLInputElement>) => {
      const [, hh, mm] = /^\s*(\d{1,2})[:.h](\d{2})(?!\d)/.exec(e.clipboardData.getData("text")) ?? [];
      if (!hh || readOnly) return;
      e.preventDefault();
      set(Math.min(23, Number(hh)), Math.min(59, Number(mm)));
    },
    onChange: (e: React.ChangeEvent<HTMLInputElement>) => {
      const v = e.target.value.replace(/\D/g, "").slice(0, 2);
      // No hour goes on after 3 to 9, and no minute after 6 to 9: the one digit is all of it.
      if (v.length < 2 && Number(v) <= (part === "h" ? 2 : 5)) return setDraft({ ...pending.current, [part]: v });
      commit(part, v);
      if (part === "h") minutes.current?.focus();
    },
    onBlur: () => {
      const v = pending.current[part];
      if (v) commit(part, v);
      else if (v === "") setDraft({ ...pending.current, [part]: undefined });
    },
    className: cn(
      "w-20 flex-none bg-transparent tabular text-fg outline-none disabled:text-fg-disabled coarse:w-24",
      part === "h" ? "text-right" : "text-left",
    ),
  });
  const control = (
    <InputGroup
      ref={ref}
      size={size}
      leadingIcon
      disabled={disabled}
      readOnly={readOnly}
      invalid={!!error}
      className={cn("w-auto self-start", fc.className)}
      {...(force ? { "data-force": force } : {})}
      role="group"
      {...(labelId && !ariaLabel ? { "aria-labelledby": labelId } : { "aria-label": ariaLabel ?? t("timeInput.time", "Time") })}
    >
      <Icon icon={icons.time} size="sm" className="text-fg-tertiary" />
      <span className="flex items-center">
        <input ref={hours} {...seg("h")} aria-label={t("timeInput.hours", "Hours")} {...(id ? { id } : {})} {...fc.controlProps} />
        <span className="px-1 text-fg-tertiary" aria-hidden>
          :
        </span>
        <input ref={minutes} {...seg("m")} aria-label={t("timeInput.minutes", "Minutes")} />
      </span>
      {utc && <InputGroup.Addon>UTC</InputGroup.Addon>}
    </InputGroup>
  );
  return fc.wrap(control);
});
TimeInput.displayName = "TimeInput";
