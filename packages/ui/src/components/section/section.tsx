import { Children, forwardRef, type ReactNode } from "react";
import { cn } from "../../utils/cn.js";
import { useStarts } from "../../utils/inset.js";
import { NavWordmark } from "../logo/nav-wordmark.js";
import { SectionHeader, SettingsHeader } from "./section-header.js";

export const KAESO_SECTION_VARIANTS = {
  spacing: {
    default: { classes: "mt-40 first:mt-0", description: "40px between sections (default)" },
    settings: {
      classes: "mt-40 first:mt-32",
      description: "A section of a settings page: 40px between sections, and its actions stay on the heading's line on a phone too",
    },
    none: { classes: "", description: "No outer spacing: in a sheet, whose column puts 32px between its parts" },
  },
} as const;
export const KAESO_SECTION_DEFAULT_VARIANTS = { spacing: "default" } as const;

export interface SectionProps {
  title?: ReactNode | undefined;
  description?: ReactNode | undefined;
  actions?: ReactNode | undefined;
  /** A rule under the heading and a larger title, for a document; a page and a sheet part their sections by room alone. */
  rule?: boolean | undefined;
  spacing?: keyof typeof KAESO_SECTION_VARIANTS.spacing | undefined;
  children: ReactNode;
  className?: string | undefined;
}

export const Section = forwardRef<HTMLElement, SectionProps>(function Section(
  { title, description, actions, rule, spacing = "default", children, className },
  ref,
) {
  const starts = useStarts() && spacing === "settings";
  const Header = spacing === "settings" ? SettingsHeader : SectionHeader;
  return (
    <section ref={ref} className={cn(KAESO_SECTION_VARIANTS.spacing[spacing].classes, starts && "first:mt-16", className)}>
      {(title || actions) && <Header title={title} description={description} actions={actions} rule={rule} />}
      {children}
    </section>
  );
});
Section.displayName = "Section";

export const SplitView = forwardRef<HTMLDivElement, { children: ReactNode; aside: ReactNode; className?: string | undefined }>(function SplitView(
  { children, aside, className },
  ref,
) {
  return (
    <div ref={ref} className={cn("grid grid-cols-1 lg:grid-cols-aside", className)}>
      <div className="min-w-0 lg:pr-32">{children}</div>
      <aside className="mt-32 min-w-0 lg:mt-0 lg:pl-32 lg:hairline-l">
        <div className="flex flex-col gap-32 lg:sticky lg:top-16">{aside}</div>
      </aside>
    </div>
  );
});
SplitView.displayName = "SplitView";

export const AuthLayout = forwardRef<
  HTMLDivElement,
  { title: ReactNode; description?: ReactNode | undefined; children?: ReactNode | undefined; footer?: ReactNode | undefined; className?: string | undefined }
>(function AuthLayout({ title, description, children, footer, className }, ref) {
  return (
    <div ref={ref} className={cn("relative flex min-h-dvh flex-col items-center bg-panel px-16 py-64 text-fg", className)}>
      <div className="absolute top-0 left-0 mt-8 flex h-52 items-center px-16 sm:px-28">
        <NavWordmark />
      </div>
      <div className="flex w-full max-w-auth flex-1 flex-col justify-center">
        <h1 className="text-center text-title-lg font-semibold text-fg text-balance wrap-break-word">{title}</h1>
        {description && <p className="mt-8 text-center text-body-lg font-regular text-fg-secondary text-pretty wrap-break-word">{description}</p>}
        {Children.toArray(children).length > 0 && <div className="mt-24 flex flex-col gap-16">{children}</div>}
      </div>
      {footer && <div className="mt-48 w-full max-w-auth text-center text-small text-fg-secondary text-pretty">{footer}</div>}
    </div>
  );
});
AuthLayout.displayName = "AuthLayout";
