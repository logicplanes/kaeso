import { forwardRef, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { NavWordmark } from "../logo/nav-wordmark.js";

export interface AboutHeaderProps {
  name?: string | undefined;
  tagline?: ReactNode | undefined;
  versionLabel?: ReactNode | undefined;
  version?: ReactNode | undefined;
  badge?: ReactNode | undefined;
  meta?: ReactNode | undefined;
  actions?: ReactNode | undefined;
  className?: string | undefined;
}

// The shell's own wordmark, set large: Logo's parts would bring the mark's and lockup's drawings into every page.
export const AboutHeader = forwardRef<HTMLDivElement, AboutHeaderProps>(function AboutHeader(
  { name = "Kaeso", tagline, versionLabel, version, badge, meta, actions, className },
  ref,
) {
  return (
    <div ref={ref} className={cn("flex flex-col items-center text-center", className)}>
      <NavWordmark title={name} className="h-40 w-200 text-fg" />
      {tagline && <p className="mt-16 max-w-summary text-body-lg font-regular text-balance text-fg-secondary">{tagline}</p>}
      {version !== undefined && (
        <>
          <p className="mt-56 text-caption text-fg-tertiary">{versionLabel}</p>
          <div className="mt-4 text-metric font-medium text-fg wrap-anywhere">{version}</div>
        </>
      )}
      {(badge || meta) && (
        <div className="mt-12 flex flex-wrap items-center justify-center gap-x-8 gap-y-4">
          {badge}
          {meta && <span className="text-small text-fg-secondary">{meta}</span>}
        </div>
      )}
      {actions && <div className="mt-32 flex flex-wrap items-center justify-center gap-8">{actions}</div>}
    </div>
  );
});
AboutHeader.displayName = "AboutHeader";
