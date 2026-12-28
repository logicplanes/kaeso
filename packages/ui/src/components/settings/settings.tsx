import type * as React from "react";
import { createContext, forwardRef, isValidElement, useId, type CSSProperties, type MouseEvent, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useLinkComponent } from "../../utils/link-provider.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon, type IconData } from "../icon/icon.js";
import { isCompactRowControl } from "../../utils/row-control.js";
import { RowDescription } from "../../utils/row-description.js";

export const KAESO_SETTINGS_VARIANTS = {
  row: {
    default: { classes: "min-h-60 py-10", description: "Title and description: at least 60px" },
    single: { classes: "min-h-48 py-8", description: "One line: 48px" },
    open: { classes: "pt-12 pb-20", description: "Opened: a form or a list across the row under its title" },
  },
} as const;
export const KAESO_SETTINGS_DEFAULT_VARIANTS = { row: "default" } as const;

// `row-field` in kaeso.css reads it; without it a list to choose from is 240px wide.
const NARROW = { "--k-settings-field": "120px" } as CSSProperties;

export interface SettingsGroupProps {
  children: ReactNode;
  fields?: "default" | "narrow" | undefined;
  className?: string | undefined;
  "aria-label"?: string | undefined;
}

export const SettingsGroup = forwardRef<HTMLDivElement, SettingsGroupProps>(function SettingsGroup({ children, fields = "default", className, ...props }, ref) {
  return (
    <GroupSurface.Provider value={true}>
      <div
        ref={ref}
        role="group"
        data-framed=""
        className={cn("flex flex-col overflow-hidden rounded-group bg-raised shadow-xs", className)}
        {...(fields === "narrow" ? { style: NARROW } : {})}
        {...props}
      >
        {children}
      </div>
    </GroupSurface.Provider>
  );
});
SettingsGroup.displayName = "SettingsGroup";

export const GroupSurface = createContext(false);

export interface SettingsRowProps {
  title: ReactNode;
  description?: ReactNode | undefined;
  icon?: IconData | undefined;
  control?: ReactNode | undefined;
  value?: ReactNode | undefined;
  href?: string | undefined;
  onClick?: ((e: MouseEvent<HTMLElement>) => void) | undefined;
  id?: string | undefined;
  danger?: boolean | undefined;
  children?: ReactNode | undefined;
  className?: string | undefined;
  "data-force"?: string | undefined;
}

export const SettingsRow = forwardRef<HTMLDivElement, SettingsRowProps>(function SettingsRow(
  { title, description, icon, control, value, href, onClick, id, danger, children, className, "data-force": force },
  ref,
) {
  const LinkComp = useLinkComponent();
  const navigates = !!(href || onClick);
  // A switch is as narrow as a chevron, so it keeps its place at the row's end on a phone instead of dropping under the text.
  const auto = useId();
  const descriptionId = `${id ?? `k-row-${auto}`}-description`;
  const compact = isValidElement(control) && isCompactRowControl(control.type);
  const body = (
    <>
      {icon && (
        <span className="inline-flex size-20 shrink-0 items-center justify-center text-fg-secondary">
          <Icon icon={icon} size="md" />
        </span>
      )}
      <span className={cn("flex min-w-0 flex-1 flex-col wrap-anywhere", description ? "basis-160" : "basis-80")}>
        <span id={id ? `${id}-title` : undefined} className={cn("text-body font-medium", danger ? "text-danger-text" : "text-fg")}>
          {title}
        </span>
        {description && (
          <span id={descriptionId} className="text-small text-fg-secondary text-pretty">
            {description}
          </span>
        )}
      </span>
      {control && (
        <span data-row-control="" data-line-end="" className={cn("flex max-w-full shrink-0 items-center", !compact && "row-field rings-quiet")}>
          <RowDescription.Provider value={description ? descriptionId : undefined}>{control}</RowDescription.Provider>
        </span>
      )}
      {(value !== undefined || navigates) && !control && (
        <span className="flex max-w-full shrink-0 items-center gap-6 text-body text-fg-secondary tabular">
          {value}
          {navigates && <Icon icon={icons.chevronRight} size="sm" className="text-fg-tertiary" />}
        </span>
      )}
      {children && <div className="basis-full">{children}</div>}
    </>
  );
  const classes = cn(
    "@container relative flex w-full flex-wrap items-center gap-x-16 gap-y-8 px-20 text-start",
    KAESO_SETTINGS_VARIANTS.row[children ? "open" : description ? "default" : "single"].classes,
    "not-first:hairline-t",
    navigates && "cursor-pointer transition-control hover:bg-raised-hover active:bg-raised-pressed focus-ring-inset first:rounded-t-group last:rounded-b-group",
    className,
  );
  if (href) {
    return (
      <LinkComp ref={ref as React.Ref<HTMLAnchorElement>} href={href} className={classes} {...(force ? { "data-force": force } : {})}>
        {body}
      </LinkComp>
    );
  }
  if (onClick) {
    return (
      <button ref={ref as React.Ref<HTMLButtonElement>} type="button" onClick={onClick} className={classes} {...(force ? { "data-force": force } : {})}>
        {body}
      </button>
    );
  }
  return (
    <div ref={ref} className={classes} {...(force ? { "data-force": force } : {})}>
      {body}
    </div>
  );
});
SettingsRow.displayName = "SettingsRow";
