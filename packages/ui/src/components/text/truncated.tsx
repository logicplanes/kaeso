import { forwardRef, type HTMLAttributes, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useFullText } from "../../hooks/use-full-text.js";
import { Tooltip } from "../tooltip/tooltip.js";

export interface TruncatedTextProps extends Omit<HTMLAttributes<HTMLSpanElement>, "children"> {
  children: ReactNode;
  className?: string | undefined;
  wrap?: boolean | undefined;
  /** What the text doesn't say itself, such as why. It is shown whether the text is cut off or not, after all of it where it is. */
  hint?: ReactNode | undefined;
}

export const TruncatedText = forwardRef<HTMLSpanElement, TruncatedTextProps>(function TruncatedText(
  { children, className, wrap = false, hint, ...props },
  ref,
) {
  const { full, stop, ref: watched } = useFullText(children, !wrap, ref, !!hint);
  return (
    <Tooltip
      content={
        full && hint ? (
          <>
            {full}
            {" · "}
            {hint}
          </>
        ) : (
          hint || full
        )
      }
      shape={full ? "multiline" : "pill"}
      disabled={!full && !hint}
    >
      <span
        {...props}
        ref={watched}
        className={cn(wrap ? "text-pretty" : "truncate", stop && "rounded-code focus-ring", className)}
        {...(stop ? { tabIndex: 0 } : {})}
      >
        {children}
      </span>
    </Tooltip>
  );
});
TruncatedText.displayName = "TruncatedText";
