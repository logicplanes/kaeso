import { forwardRef, type HTMLAttributes, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { Kbd } from "../kbd/kbd.js";

export interface TooltipSurfaceProps extends HTMLAttributes<HTMLDivElement> {
  children?: ReactNode | undefined;
  shortcut?: string[] | string[][] | undefined;
}

// A dark island in both themes, so it never reads as another light control beside the one it names. A line of it is as high as
// its corners are round, so one line is a pill and more lines keep the pill's corner, whatever the language makes of the text.
export const TooltipSurface = forwardRef<HTMLDivElement, TooltipSurfaceProps>(function TooltipSurface({ children, shortcut, className, ...props }, ref) {
  return (
    <div
      ref={ref}
      role="tooltip"
      data-theme="dark"
      className={cn(
        "flex w-max max-w-280 items-center gap-8 rounded-tooltip bg-tooltip px-12 py-5 text-start text-small font-medium text-pretty wrap-anywhere text-fg shadow-xs",
        className,
      )}
      {...props}
    >
      <span className="line-clamp-12 min-w-0">{children}</span>
      {shortcut && <Kbd keys={shortcut} tone="plain" className="-my-2 shrink-0 text-fg-secondary" />}
    </div>
  );
});
TooltipSurface.displayName = "TooltipSurface";
