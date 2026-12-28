import { forwardRef, type HTMLAttributes, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";

interface WithInspectorProps extends HTMLAttributes<HTMLDivElement> {
  children: ReactNode;
  inspector: ReactNode;
  label: string | undefined;
  width?: string | undefined;
}

/** The body of a route editor: the canvas, and at its side, or under it where the page is narrow, what edits the selected step. */
export const WithInspector = forwardRef<HTMLDivElement, WithInspectorProps>(function WithInspector(
  { children, inspector, label, width = "lg:w-400", className, ...props },
  ref,
) {
  return (
    <div
      ref={ref}
      data-flow-workspace=""
      className={cn("flex min-h-0 flex-1 flex-col overflow-y-auto overscroll-contain scrollbar-quiet lg:flex-row lg:overflow-hidden", className)}
      {...props}
    >
      <div data-flow-workspace-canvas="" className="relative flow-stacked-height shrink-0 lg:h-auto lg:min-h-0 lg:min-w-0 lg:flex-1">
        {children}
      </div>
      {inspector && (
        <aside
          {...(label ? { "aria-label": label } : {})}
          data-flow-workspace-panel=""
          className={cn("relative shrink-0 max-lg:divider-t lg:min-h-0 lg:overflow-y-auto lg:overscroll-contain lg:scrollbar-quiet lg:divider-l", width)}
        >
          {inspector}
        </aside>
      )}
    </div>
  );
});
WithInspector.displayName = "WithInspector";
