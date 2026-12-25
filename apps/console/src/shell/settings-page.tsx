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

// The room a row's control takes; a field drops under the text on a phone.
const CONTROLS = {
  field: "h-32 w-240",
  number: "h-32 w-240 sm:w-160",
  select: "h-32 w-120 sm:w-160",
  button: "h-32 w-64",
  switch: "h-20 w-36",
  value: "h-20 w-64",
  id: "h-24 w-240",
} as const;

/** A row still loading, with the texts it will have, so it breaks into as many lines as they do in every language and at every width. */
export interface LoadingRow {
  title?: string;
  hint?: string;
  control?: keyof typeof CONTROLS;
}

interface LoadingShape {
  /** How many rows, where their texts come with the settings. */
  rows: number | LoadingRow[];
  lines?: 1 | 2;
}

type LoadingSection = LoadingShape & { title?: ReactNode; description?: string };

/** The heading of a section whose name comes with its settings. */
export const headingLoading = <Skeleton shape="line" className="w-96" />;

/** Rows that take the place of a section's own while they load. */
export function RowsLoading({ rows, lines = 2, announce = true }: LoadingShape & { announce?: boolean }) {
  const list: LoadingRow[] = typeof rows === "number" ? Array.from({ length: rows }, () => ({})) : rows;
  return (
    <SettingsGroup>
      {list.map(({ title, hint, control }, i) => (
        <SettingsRow
          key={i}
          title={
            <>
              {title ? <Skeleton text={title} /> : <Skeleton shape="word" className="w-120" />}
              {announce && i === 0 && <Skeleton announce className="hidden" />}
            </>
          }
          description={hint ? <Skeleton text={hint} /> : lines === 2 && !title ? <Skeleton shape="word" className="w-240 max-w-full" /> : undefined}
          control={control && <Skeleton shape="control" className={CONTROLS[control]} />}
        />
      ))}
    </SettingsGroup>
  );
}

// A page whose settings come in titled sections passes them, so its loading shape has their headings and rows, and nothing
// under it moves when the settings arrive.
export function SettingsLoading({ rows = 3, sections }: { rows?: number; sections?: LoadingSection[] }) {
  return (sections ?? [{ rows }]).map(({ title, description, ...shape }, i) => (
    <Section key={i} spacing="settings" {...(title ? { title } : {})} {...(description ? { description } : {})}>
      <RowsLoading {...shape} announce={i === 0} />
    </Section>
  ));
}
