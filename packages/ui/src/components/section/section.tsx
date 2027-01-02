import { forwardRef, type ReactNode } from "react";
import { cn } from "@logicplanes/taso/utils";
import { useStarts } from "@logicplanes/taso/parts";
import { SectionHeader, SettingsHeader } from "./section-header.js";

export const KAESO_SECTION_VARIANTS = {
  spacing: {
    default: { classes: "mt-40 first:mt-0", description: "40px between sections (default)" },
    settings: {
      classes: "mt-40 first:mt-32",
      description: "A section of a settings page: heading and actions on one line, the description under the content",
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
  const settings = spacing === "settings";
  return (
    <section ref={ref} className={cn(KAESO_SECTION_VARIANTS.spacing[spacing].classes, starts && "first:mt-0", className)}>
      {(title || actions) &&
        (settings ? (
          <SettingsHeader title={title} actions={actions} />
        ) : (
          <SectionHeader title={title} description={description} actions={actions} rule={rule} />
        ))}
      {children}
      {settings && description && <p className="mt-8 text-small text-pretty text-fg-secondary">{description}</p>}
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
