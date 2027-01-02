import { forwardRef, type ReactNode } from "react";
import { cn } from "@logicplanes/taso/utils";
import { figures } from "@logicplanes/taso/parts";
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
    <div ref={ref} className={cn("flex w-full flex-col items-center text-center", className)}>
      <NavWordmark title={name} className="h-auto w-full text-fill-3" />
      {tagline && <p className="mt-48 text-title-sm font-regular text-balance text-fg">{tagline}</p>}
      {version !== undefined && (
        <p className={cn("mt-20 text-body text-fg-secondary wrap-anywhere", figures(version))}>
          {versionLabel && <>{versionLabel} </>}
          {version}
        </p>
      )}
      {(badge || meta) && (
        <div className="mt-6 flex flex-wrap items-center justify-center gap-x-8 gap-y-4 text-body text-fg-secondary">
          {meta}
          {badge}
        </div>
      )}
      {actions && <div className="mt-20 flex flex-wrap items-center justify-center gap-8">{actions}</div>}
    </div>
  );
});
AboutHeader.displayName = "AboutHeader";
