import type { ReactNode } from "react";
import { AppFrame, SettingsGroup, SettingsRow, Section, Skeleton } from "@logicplanes/kaeso-ui";
import { usePageTitle } from "./title";
import { useBar } from "./use-phone";

export function SettingsPage({
  title,
  context,
  project = false,
  description,
  plain = false,
  actions,
  children,
}: {
  title: string;
  context?: string | undefined;
  project?: boolean;
  description?: ReactNode;
  /** The name says it all, so a small window leaves the description out. */
  plain?: boolean;
  actions?: ReactNode;
  children: ReactNode;
}) {
  usePageTitle(title, context, { project });
  const bar = useBar();
  return (
    <AppFrame.Settings title={title} place={context} {...(description && !(plain && bar) ? { description } : {})} {...(actions ? { actions } : {})}>
      {children}
    </AppFrame.Settings>
  );
}

interface LoadingShape {
  rows: number;
  lines?: 1 | 2;
  fields?: boolean;
}

type LoadingSection = LoadingShape & { title?: ReactNode; description?: string };

/** The heading of a section whose name comes with its settings. */
export const headingLoading = <Skeleton shape="line" className="w-96" />;

/** Rows that take the place of a section's own while they load. */
export function RowsLoading({ rows, lines = 2, fields = false, announce = true }: LoadingShape & { announce?: boolean }) {
  return (
    <SettingsGroup>
      {Array.from({ length: rows }, (_, i) => (
        <SettingsRow
          key={i}
          title={<Skeleton shape="line" announce={announce && i === 0} className="my-4 w-120" />}
          {...(lines === 1 ? {} : { description: <Skeleton shape="line" className="w-240" /> })}
          {...(fields ? { control: <Skeleton shape="field" className="w-240" /> } : {})}
        />
      ))}
    </SettingsGroup>
  );
}

// A page whose settings come in titled sections passes them, so its loading shape has their headings and rows and nothing
// under it moves when the settings arrive; rows with fields get one, which drops under the text on a phone as theirs do.
export function SettingsLoading({ rows = 3, sections }: { rows?: number; sections?: LoadingSection[] }) {
  return (sections ?? [{ rows }]).map(({ title, description, ...shape }, i) => (
    <Section key={i} spacing="settings" {...(title ? { title } : {})} {...(description ? { description } : {})}>
      <RowsLoading {...shape} announce={i === 0} />
    </Section>
  ));
}
