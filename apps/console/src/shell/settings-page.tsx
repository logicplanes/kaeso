import type { ReactNode } from "react";
import { AppFrame, SettingsGroup, SettingsRow, Section, Skeleton } from "@logicplanes/kaeso-ui";
import { usePageTitle } from "./title";

export function SettingsPage({
  title,
  context,
  project = false,
  description,
  actions,
  children,
}: {
  title: string;
  context?: string | undefined;
  project?: boolean;
  description?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
}) {
  usePageTitle(title, context, { project });
  return (
    <AppFrame.Settings title={title} {...(description ? { description } : {})} {...(actions ? { actions } : {})}>
      {children}
    </AppFrame.Settings>
  );
}

type LoadingSection = { title?: string; description?: string; rows: number; lines?: 1 | 2; fields?: boolean };

// A page whose settings come in titled sections passes them, so its loading shape has their headings and rows and nothing
// under it moves when the settings arrive; rows with fields get one, which drops under the text on a phone as theirs do.
export function SettingsLoading({ rows = 3, sections }: { rows?: number; sections?: LoadingSection[] }) {
  return (sections ?? [{ rows }]).map((section, s) => (
    <Section
      key={s}
      spacing="settings"
      {...(section.title ? { title: section.title } : {})}
      {...(section.description ? { description: section.description } : {})}
    >
      <SettingsGroup>
        {Array.from({ length: section.rows }, (_, i) => (
          <SettingsRow
            key={i}
            title={<Skeleton shape="line" announce={s === 0 && i === 0} className="my-4 w-120" />}
            {...(section.lines === 1 ? {} : { description: <Skeleton shape="line" className="w-240" /> })}
            {...(section.fields ? { control: <Skeleton shape="field" className="w-240" /> } : {})}
          />
        ))}
      </SettingsGroup>
    </Section>
  ));
}
