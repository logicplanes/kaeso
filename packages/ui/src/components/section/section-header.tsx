import { forwardRef, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";

export const SectionHeader = forwardRef<HTMLElement, { title: ReactNode; description: ReactNode; actions: ReactNode; rule?: boolean | undefined }>(
  function SectionHeader({ title, description, actions, rule = false }, ref) {
    return (
      <header
        ref={ref}
        className={cn("flex flex-wrap justify-between gap-x-16 gap-y-12 pb-12", rule ? "mb-16 rule-b" : "mb-4", description ? "items-end" : "items-center")}
      >
        <div className="flex min-w-0 flex-col gap-2 sm:grow sm:basis-240">
          {title && <h2 className={cn("font-semibold text-balance text-fg", rule ? "text-title-sm" : "text-body-lg")}>{title}</h2>}
          {description && <p className="text-small text-pretty text-fg-secondary">{description}</p>}
        </div>
        {actions && (
          <div data-line-end="" className="flex max-w-full shrink-0 flex-wrap items-center gap-8 *:max-w-full *:min-w-0">
            {actions}
          </div>
        )}
      </header>
    );
  },
);
SectionHeader.displayName = "SectionHeader";

export const SettingsHeader = forwardRef<HTMLElement, { title: ReactNode; description: ReactNode; actions: ReactNode; rule?: boolean | undefined }>(
  function SettingsHeader({ title, description, actions }, ref) {
    return (
      <header ref={ref} className="flex flex-col pb-12">
        <div className="flex min-h-24 items-center justify-between gap-16">
          {title && <h2 className="min-w-0 text-body-lg font-semibold text-balance text-fg">{title}</h2>}
          {actions && (
            <div data-line-end="" className="-my-4 ml-auto flex shrink-0 items-center gap-4">
              {actions}
            </div>
          )}
        </div>
        {description && <p className="text-small text-pretty text-fg-secondary">{description}</p>}
      </header>
    );
  },
);
SettingsHeader.displayName = "SettingsHeader";
