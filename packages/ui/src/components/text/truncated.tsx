import { forwardRef, type HTMLAttributes, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useFullText } from "../../hooks/use-full-text.js";
import { Tooltip } from "../tooltip/tooltip.js";

export interface TruncatedTextProps extends Omit<HTMLAttributes<HTMLSpanElement>, "children"> {
  children: ReactNode;
  className?: string | undefined;
  wrap?: boolean | undefined;
}

export const TruncatedText = forwardRef<HTMLSpanElement, TruncatedTextProps>(function TruncatedText({ children, className, wrap = false, ...props }, ref) {
  const { full, stop, ref: watched } = useFullText(children, !wrap, ref);
  return (
    <Tooltip content={full} shape="multiline" disabled={!full}>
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
