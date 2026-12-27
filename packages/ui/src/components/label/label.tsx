import { forwardRef, type LabelHTMLAttributes, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useUiText } from "../../i18n/context.js";

export interface LabelProps extends LabelHTMLAttributes<HTMLLabelElement> {
  optional?: boolean | undefined;
  "data-disabled"?: "" | undefined;
  children: ReactNode;
}

export const Label = forwardRef<HTMLLabelElement, LabelProps>(function Label({ optional, className, children, ...props }, ref) {
  const t = useUiText();
  return (
    <label
      ref={ref}
      className={cn("text-body font-medium text-fg disabled:text-fg-tertiary", optional && "flex items-baseline justify-between gap-16", className)}
      {...props}
    >
      {optional ? <span className="min-w-0">{children}</span> : children}
      {optional && (
        <span className={cn("shrink-0 text-small font-regular", props["data-disabled"] === undefined && "text-fg-secondary")}>
          {t("label.optional", "Optional")}
        </span>
      )}
    </label>
  );
});
Label.displayName = "Label";
