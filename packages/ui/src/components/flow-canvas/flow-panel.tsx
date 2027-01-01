import { forwardRef, useId, type HTMLAttributes, type ReactNode } from "react";
import { cn } from "@logicplanes/taso/utils";

export interface FlowCanvasPanelProps extends Omit<HTMLAttributes<HTMLElement>, "title"> {
  title: ReactNode;
  description?: ReactNode | undefined;
  actions?: ReactNode | undefined;
  children?: ReactNode | undefined;
}

export const FlowPanel = forwardRef<HTMLElement, FlowCanvasPanelProps>(function FlowCanvasPanel(
  { title, description, actions, children, className, ...props },
  ref,
) {
  const id = `k-flow-panel-${useId().replace(/[^\w-]/g, "")}`;
  return (
    <section ref={ref} aria-labelledby={id} className={cn("flex flex-col px-gutter pt-20 pb-40", className)} {...props}>
      <header className="flex min-h-32 items-center justify-between gap-12">
        <h2 id={id} className="min-w-0 text-title-sm font-semibold text-balance text-fg">
          {title}
        </h2>
        {actions && <div className="flex shrink-0 items-center gap-8">{actions}</div>}
      </header>
      {description && <p className="mt-4 text-small text-fg-secondary">{description}</p>}
      {children && <div className="mt-20 flex flex-col gap-20">{children}</div>}
    </section>
  );
});
FlowPanel.displayName = "FlowCanvas.Panel";
