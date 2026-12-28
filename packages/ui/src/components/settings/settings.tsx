import type * as React from "react";
import {
  createContext,
  forwardRef,
  isValidElement,
  useContext,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type MouseEvent,
  type ReactElement,
  type ReactNode,
} from "react";
import { cn } from "../../utils/cn.js";
import { PlateContent } from "../../utils/inset.js";
import { mergeRefs } from "../../utils/merge-refs.js";
import { isExternalHref, useLinkComponent } from "../../utils/link-provider.js";
import { NewTabNote } from "../../utils/new-tab-note.js";
import { icons } from "../../icons/vocabulary.js";
import { Icon, type IconData } from "../icon/icon.js";
import { isCompactRowControl } from "../../utils/row-control.js";
import { RowDescription } from "../../utils/row-description.js";

export const KAESO_SETTINGS_VARIANTS = {
  row: {
    default: { classes: "min-h-60 py-10", description: "Title and description: at least 60px" },
    single: { classes: "min-h-48 py-8", description: "One line: 48px" },
    open: { classes: "pt-12 pb-20", description: "Opened: a form or a list across the row under its title" },
    log: { classes: "min-h-44 py-10", description: "In a group with `plain`: 44px, on the page itself" },
  },
  padding: {
    default: { classes: "gap-20 p-20", description: "A panel's content: 20px around it and between its parts (default)" },
    compact: { classes: "gap-12 px-20 py-14", description: "One line of text and buttons" },
  },
} as const;
export const KAESO_SETTINGS_DEFAULT_VARIANTS = { row: "default", padding: "default" } as const;

// `row-field` in kaeso.css reads it; without it a list to choose from is 240px wide.
const NARROW = { "--k-settings-field": "120px" } as CSSProperties;

const PlainRows = createContext(false);

export interface SettingsGroupProps {
  children: ReactNode;
  fields?: "default" | "narrow" | undefined;
  plain?: boolean | undefined;
  className?: string | undefined;
  "aria-label"?: string | undefined;
}

export const SettingsGroup = forwardRef<HTMLDivElement, SettingsGroupProps>(function SettingsGroup(
  { children, fields = "default", plain = false, className, ...props },
  ref,
) {
  if (plain)
    return (
      <PlainRows.Provider value>
        <div ref={ref} role="list" className={cn("flex flex-col hairline-t", className)} {...props}>
          {children}
        </div>
      </PlainRows.Provider>
    );
  return (
    <PlateContent group>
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
    </PlateContent>
  );
});
SettingsGroup.displayName = "SettingsGroup";

export interface SettingsPanelProps {
  children: ReactNode;
  foot?: ReactNode | undefined;
  padding?: keyof typeof KAESO_SETTINGS_VARIANTS.padding | undefined;
  state?: string | undefined;
  className?: string | undefined;
  "aria-label"?: string | undefined;
}

export const SettingsPanel = forwardRef<HTMLElement, SettingsPanelProps>(function SettingsPanel(
  { children, foot, padding = "default", state, className, ...props },
  ref,
) {
  const panel = useRef<HTMLElement | null>(null);
  const refs = useMemo(() => mergeRefs(panel, ref), [ref]);
  const height = useRef<number>(undefined);
  const [was, setWas] = useState<{ state: string | undefined; room?: number | undefined }>({ state });
  if (was.state !== state) setWas({ state, room: height.current });
  useLayoutEffect(() => {
    height.current = panel.current?.offsetHeight;
  });
  return (
    <PlateContent group>
      {/* From one state to the next the panel may grow but never gets lower, so what stands under it is never pulled up. */}
      <section
        ref={refs}
        data-framed=""
        className={cn("flex flex-col overflow-hidden rounded-group bg-raised shadow-xs", className)}
        style={{ minHeight: was.room }}
        {...props}
      >
        <div className={cn("flex flex-1 flex-col", KAESO_SETTINGS_VARIANTS.padding[padding].classes)}>{children}</div>
        {foot && <div className="flex flex-wrap items-center justify-between gap-x-24 gap-y-4 px-20 py-12 text-small text-fg hairline-t">{foot}</div>}
      </section>
    </PlateContent>
  );
});
SettingsPanel.displayName = "SettingsPanel";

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
  const plain = useContext(PlainRows);
  const external = !!href && isExternalHref(href);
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
          {navigates && <Icon icon={external ? icons.externalLink : icons.chevronRight} size="sm" className="text-fg-tertiary" />}
          {external && <NewTabNote />}
        </span>
      )}
      {children && <div className="basis-full">{children}</div>}
    </>
  );
  const classes = cn(
    "@container relative flex w-full flex-wrap items-center gap-x-16 gap-y-8 text-start",
    plain ? "hairline-b" : "px-20 not-first:hairline-t",
    KAESO_SETTINGS_VARIANTS.row[children ? "open" : plain ? "log" : description ? "default" : "single"].classes,
    navigates && "cursor-pointer transition-control focus-ring-inset",
    navigates && (plain ? "hover:bg-fill-1 active:bg-fill-2" : "hover:bg-raised-hover active:bg-raised-pressed first:rounded-t-group last:rounded-b-group"),
    className,
  );
  const row = (node: ReactElement) => (plain ? <div role="listitem">{node}</div> : node);
  if (href) {
    return row(
      <LinkComp
        ref={ref as React.Ref<HTMLAnchorElement>}
        href={href}
        className={classes}
        {...(external ? { target: "_blank", rel: "noopener noreferrer" } : {})}
        {...(force ? { "data-force": force } : {})}
      >
        {body}
      </LinkComp>,
    );
  }
  if (onClick) {
    return row(
      <button ref={ref as React.Ref<HTMLButtonElement>} type="button" onClick={onClick} className={classes} {...(force ? { "data-force": force } : {})}>
        {body}
      </button>,
    );
  }
  return row(
    <div ref={ref} className={classes} {...(force ? { "data-force": force } : {})}>
      {body}
    </div>,
  );
});
SettingsRow.displayName = "SettingsRow";
