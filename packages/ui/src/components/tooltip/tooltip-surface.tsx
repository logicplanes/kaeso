import { forwardRef, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { Kbd } from "../kbd/kbd.js";
import { KAESO_TOOLTIP_VARIANTS } from "./tooltip.js";

export interface TooltipSurfaceProps {
  children: ReactNode;
  shortcut?: string[] | string[][] | undefined;
  shape?: keyof typeof KAESO_TOOLTIP_VARIANTS.shape | undefined;
}

export const TooltipSurface = forwardRef<HTMLDivElement, TooltipSurfaceProps>(function TooltipSurface({ children, shortcut, shape = "pill" }, ref) {
  return (
    <div
      ref={ref}
      role="tooltip"
      data-theme="dark"
      className={cn("inline-flex items-center gap-8 bg-tooltip text-small font-medium text-fg shadow-xs", KAESO_TOOLTIP_VARIANTS.shape[shape].classes)}
    >
      <span>{children}</span>
      {shortcut && <Kbd keys={shortcut} />}
    </div>
  );
});
TooltipSurface.displayName = "TooltipSurface";
