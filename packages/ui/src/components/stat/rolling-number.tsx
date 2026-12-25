import { forwardRef, useEffect, useRef, type CSSProperties } from "react";
import { useLocale } from "../../i18n/context.js";
import { cn } from "../../utils/cn.js";

export const KAESO_ROLLING_NUMBER_VARIANTS = {} as const;
export const KAESO_ROLLING_NUMBER_DEFAULT_VARIANTS = {} as const;

export interface RollingNumberProps {
  value: string;
  className?: string | undefined;
}

const DIGIT = /[0-9]/;
const NUMBER = /\d+(?:[.,'’\u00a0\u202f]\d+)*/;

const marks = new Map<string, string>();
function decimalMark(locale: string): string {
  let mark = marks.get(locale);
  if (!mark) {
    mark = new Intl.NumberFormat(locale).formatToParts(1.5).find((p) => p.type === "decimal")?.value ?? ".";
    marks.set(locale, mark);
  }
  return mark;
}

/**
 * Each character's place, which it keeps while the number grows: digits count from the decimal mark, and what stands before
 * and after the number from its own start. So only what is new comes in, and a sign that stays stands still.
 */
function places(value: string, locale: string): [string, string][] {
  const found = NUMBER.exec(value);
  const from = found?.index ?? value.length;
  const number = found?.[0] ?? "";
  const mark = decimalMark(locale);
  // A mark that comes twice groups digits.
  const point = number.split(mark).length === 2 ? number.indexOf(mark) : number.length;
  const part = (text: string, name: string, place: (i: number) => number) =>
    [...text].map((c, i): [string, string] => [`${name}${place(i)}${DIGIT.test(c) ? "" : c}`, c]);
  return [
    ...part(value.slice(0, from), "before", (i) => i),
    ...part(number, "place", (i) => point - i),
    ...part(value.slice(from + number.length), "after", (i) => i),
  ];
}

export const RollingNumber = forwardRef<HTMLSpanElement, RollingNumberProps>(function RollingNumber({ value, className }, ref) {
  const painted = useRef(false);
  useEffect(() => {
    painted.current = true;
  }, []);
  const locale = useLocale();
  const enter = painted.current && "motion-safe:digit-enter";
  return (
    <span ref={ref} className={cn("inline-flex whitespace-nowrap tabular", className)}>
      <span className="sr-only">{value}</span>
      <span aria-hidden className="inline-flex">
        {places(value, locale).map(([place, c]) =>
          DIGIT.test(c) ? (
            <span key={place} className={cn("digit-window", enter)}>
              <span className="digit-strip" style={{ "--k-digit": Number(c) } as CSSProperties} />
            </span>
          ) : (
            <span key={place} data-char={c} className={cn("digit-char", enter)} />
          ),
        )}
      </span>
    </span>
  );
});
RollingNumber.displayName = "RollingNumber";
