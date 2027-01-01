import { forwardRef, useEffect, useRef, type CSSProperties } from "react";
import { cn } from "@logicplanes/taso/utils";

export const KAESO_ROLLING_NUMBER_VARIANTS = {} as const;
export const KAESO_ROLLING_NUMBER_DEFAULT_VARIANTS = {} as const;

export interface RollingNumberProps {
  value: string;
  className?: string | undefined;
}

const DIGIT = /[0-9]/;

/**
 * Each character's place, which it keeps while the number grows: digits count from the decimal mark, and what stands before
 * and after the number from its own start. So only what is new comes in, and a sign that stays stands still. A mark before
 * exactly three last digits groups them, in every language.
 */
function places(value: string): [string, string][] {
  const [, before = "", number = "", after = ""] = /^(\D*)((?:\d|[.,\s](?=\d))*)(.*)$/s.exec(value) ?? [];
  const mark = number.search(/[.,](?!\d{3}$)\d+$/);
  const point = mark < 0 ? number.length : mark;
  return [before, number, after].flatMap((text, part) =>
    [...text].map((c, i): [string, string] => [`${part}${part === 1 ? point - i : i}${DIGIT.test(c) ? "" : c}`, c]),
  );
}

export const RollingNumber = forwardRef<HTMLSpanElement, RollingNumberProps>(function RollingNumber({ value, className }, ref) {
  const painted = useRef(false);
  useEffect(() => {
    painted.current = true;
  }, []);
  const enter = painted.current && "motion-safe:digit-enter";
  return (
    <span ref={ref} className={cn("inline-flex whitespace-nowrap tabular", className)}>
      <span className="sr-only">{value}</span>
      <span aria-hidden className="inline-flex">
        {places(value).map(([place, c]) =>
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
