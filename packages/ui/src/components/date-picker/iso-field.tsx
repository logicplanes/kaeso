import { useState } from "react";
import { InputGroup } from "../input/input-group.js";
import { formatISODate } from "../../format/index.js";
import { useLocale, useUiText, type UiText } from "../../i18n/context.js";
import { parseDay } from "./parse-day.js";

export type IsoProblem = "format" | "unavailable" | "missing" | null;

export function IsoField({
  label,
  value,
  onCommit,
  onEnter,
  onEmpty,
  onProblem,
  errorId,
  invalid,
}: {
  label: string;
  value: Date | undefined;
  onCommit: (d: Date) => boolean | void;
  /** Enter, once what is typed has been taken. */
  onEnter: () => void;
  /** Emptied, where no day is an answer too; elsewhere the day comes back. */
  onEmpty?: (() => void) | undefined;
  onProblem: (problem: IsoProblem) => void;
  errorId: string;
  invalid: boolean;
}) {
  const t = useUiText();
  const locale = useLocale();
  const written = value ? formatISODate(value) : "";
  const [text, setText] = useState(written);
  const [shown, setShown] = useState(written);
  if (written !== shown) {
    setShown(written);
    setText(written);
  }
  const commit = () => {
    const typed = text.trim();
    const d = parseDay(typed, locale);
    if (typed && !d) onProblem("format");
    else if (d && formatISODate(d) !== written && onCommit(d) === false) onProblem("unavailable");
    else {
      if (!typed && written) onEmpty?.();
      setText(d ? formatISODate(d) : onEmpty ? "" : written);
      onProblem(null);
      return true;
    }
    return false;
  };
  return (
    <InputGroup size="sm" className="flex-1" invalid={invalid}>
      <InputGroup.Input
        aria-label={label}
        placeholder={t("datePicker.isoPlaceholder", "YYYY-MM-DD")}
        value={text}
        inputMode="numeric"
        className="mono text-small"
        {...(invalid ? { "aria-invalid": true, "aria-describedby": errorId } : {})}
        onChange={(e) => {
          const next = e.target.value;
          // A phone's keypad of digits has no hyphen, so they come by themselves.
          setText(next.length > text.length ? next.replace(/^(\d{4})(\d{1,2})$/, "$1-$2").replace(/^(\d{4}-\d\d)(\d{1,2})$/, "$1-$2") : next);
        }}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key !== "Enter" || e.nativeEvent.isComposing) return;
          e.preventDefault();
          // The form under it would be saved without this day.
          e.stopPropagation();
          if (commit()) onEnter();
        }}
      />
    </InputGroup>
  );
}

export const ISO_PROBLEM = "mt-6 text-small text-pretty text-danger-text empty:mt-0";

export function isoProblemText(t: UiText, problem: IsoProblem): string {
  if (problem === "format") return t("datePicker.typeIso", "Enter the date as YYYY-MM-DD.");
  if (problem === "unavailable") return t("datePicker.unavailableDate", "This date can't be chosen. Choose another date.");
  if (problem === "missing") return t("datePicker.startFirst", "Choose a start date first.");
  return "";
}
