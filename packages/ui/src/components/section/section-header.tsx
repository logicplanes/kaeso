import { forwardRef, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";

export interface SectionHeaderProps {
  title: ReactNode;
  description: ReactNode;
  actions: ReactNode;
  rule?: boolean | undefined;
}

// The title's line is 24px high with or without actions, which reach 4px over it on both sides: a heading stands as far
// from its content beside a button as without one. Beside a title and its description, actions stand in the middle of both.
function Title({ rule, children }: { rule?: boolean | undefined; children: ReactNode }) {
  return <h2 className={cn("min-w-0 font-semibold text-balance wrap-break-word text-fg", rule ? "text-title-sm" : "text-body-lg")}>{children}</h2>;
}

function Description({ children }: { children: ReactNode }) {
  return <p className="text-small text-pretty text-fg-secondary">{children}</p>;
}

export const SectionHeader = forwardRef<HTMLElement, SectionHeaderProps>(function SectionHeader({ title, description, actions, rule = false }, ref) {
  return (
    <header ref={ref} className={cn("flex flex-wrap items-center justify-between gap-x-16 gap-y-12 pb-12", rule && "mb-16 rule-b")}>
      <div className="flex min-w-0 grow basis-120 flex-col sm:basis-240">
        {title && (
          <div className="flex min-h-24 items-center">
            <Title rule={rule}>{title}</Title>
          </div>
        )}
        {description && <Description>{description}</Description>}
      </div>
      {actions && (
        <div data-line-end="" className="-my-4 flex min-h-32 max-w-full shrink-0 flex-wrap items-center gap-8 *:max-w-full *:min-w-0">
          {actions}
        </div>
      )}
    </header>
  );
});
SectionHeader.displayName = "SectionHeader";

export const SettingsHeader = forwardRef<HTMLElement, SectionHeaderProps>(function SettingsHeader({ title, description, actions }, ref) {
  return (
    <header ref={ref} className="flex items-center justify-between gap-16 pb-12">
      <div className="flex min-w-0 grow flex-col">
        <div className="flex min-h-24 items-center">{title && <Title>{title}</Title>}</div>
        {description && <Description>{description}</Description>}
      </div>
      {actions && (
        <div data-line-end="" className="-my-4 flex shrink-0 items-center gap-4">
          {actions}
        </div>
      )}
    </header>
  );
});
SettingsHeader.displayName = "SettingsHeader";
