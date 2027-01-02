import { forwardRef, type ReactNode } from "react";
import { cn } from "@logicplanes/taso/utils";
import { figures } from "@logicplanes/taso/parts";
import { icons } from "../../icons/vocabulary.js";
import { Icon } from "@logicplanes/taso/icon";

export const KAESO_VERSION_HEAD_VARIANTS = {
  place: {
    panel: { classes: "items-start", description: "At the top of a panel: the action stands beside the version, across the panel on a phone (default)" },
    page: {
      classes: "items-center sm:flex-nowrap",
      description: "On the page itself: the action stands on the middle line of the version and the line under it",
    },
  },
} as const;
export const KAESO_VERSION_HEAD_DEFAULT_VARIANTS = { place: "panel" } as const;

export interface VersionHeadProps {
  version: ReactNode;
  from?: string | undefined;
  label?: string | undefined;
  children?: ReactNode | undefined;
  actions?: ReactNode | undefined;
  place?: keyof typeof KAESO_VERSION_HEAD_VARIANTS.place | undefined;
  className?: string | undefined;
}

export const VersionHead = forwardRef<HTMLDivElement, VersionHeadProps>(function VersionHead(
  { version, from, label, children, actions, place = "panel", className },
  ref,
) {
  const page = place === "page";
  return (
    <div ref={ref} className={cn("flex flex-wrap justify-between gap-x-24 gap-y-16", KAESO_VERSION_HEAD_VARIANTS.place[place].classes, className)}>
      <div className={cn("flex min-w-0 flex-col", page ? "gap-8" : "gap-6")}>
        <p className={cn("flex flex-wrap items-center gap-x-12 text-title-lg font-semibold text-fg sm:text-display", figures(version))}>
          {label && <span className="sr-only">{label}</span>}
          {from && (
            <>
              <span aria-hidden={label ? true : undefined} className="text-fg-tertiary">
                {from}
              </span>
              <Icon icon={icons.arrowRight} size="lg" className="text-fg-tertiary" />
            </>
          )}
          <span aria-hidden={label ? true : undefined}>{version}</span>
        </p>
        {children && <div className="flex flex-wrap items-center gap-x-8 gap-y-2 text-body text-fg-secondary">{children}</div>}
      </div>
      {actions && <div className={cn("flex flex-wrap items-center gap-8", page ? "shrink-0" : "pt-6 max-sm:w-full max-sm:*:grow")}>{actions}</div>}
    </div>
  );
});
VersionHead.displayName = "VersionHead";
