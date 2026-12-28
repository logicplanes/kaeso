import { forwardRef, useId, type HTMLAttributes, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { WithInspector } from "./with-inspector.js";

/** @deprecated The next minor release removes it with `FlowWorkspace`; the `inspector` of a `FlowCanvas` has one width. */
export const KAESO_FLOW_WORKSPACE_VARIANTS = {
  width: {
    default: { classes: "lg:w-400", description: "A 400px inspector from lg (default)" },
    wide: { classes: "lg:w-480", description: "A 480px inspector from lg, for forms with long values" },
  },
} as const;
/** @deprecated The next minor release removes it with `FlowWorkspace`. */
export const KAESO_FLOW_WORKSPACE_DEFAULT_VARIANTS = { width: "default" } as const;

/** @deprecated The next minor release removes it with `FlowWorkspace`; `FlowCanvasProps` has `inspector`. */
export interface FlowWorkspaceProps extends HTMLAttributes<HTMLDivElement> {
  children: ReactNode;
  panel?: ReactNode | undefined;
  panelLabel?: string | undefined;
  width?: keyof typeof KAESO_FLOW_WORKSPACE_VARIANTS.width | undefined;
}

const Root = forwardRef<HTMLDivElement, FlowWorkspaceProps>(function FlowWorkspace({ panel, panelLabel, width = "default", ...props }, ref) {
  return <WithInspector ref={ref} inspector={panel} label={panelLabel} width={KAESO_FLOW_WORKSPACE_VARIANTS.width[width].classes} {...props} />;
});
Root.displayName = "FlowWorkspace";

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

/** @deprecated The next minor release removes it; `FlowCanvas.Panel` takes the same props. */
export type FlowWorkspacePanelProps = FlowCanvasPanelProps;
/** @deprecated The next minor release removes it; `FlowCanvas.Panel`. */
export const FlowWorkspacePanel = forwardRef<HTMLElement, FlowWorkspacePanelProps>(function FlowWorkspacePanel(props, ref) {
  return <FlowPanel ref={ref} {...props} />;
});
FlowWorkspacePanel.displayName = "FlowWorkspace.Panel";

/** @deprecated The next minor release removes it; pass `inspector` to `FlowCanvas`, with a `FlowCanvas.Panel` in it. */
export const FlowWorkspace = Object.assign(Root, { Panel: FlowWorkspacePanel });
