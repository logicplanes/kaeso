import { createContext, useContext, type ComponentProps, type ReactNode } from "react";
import { AppFrame, SettingsGroup, SettingsRow, Section, Skeleton, Toolbar } from "@logicplanes/kaeso-ui";
import { usePageTitle } from "./title";
import { useBar } from "./use-phone";

// A page's one action is named once, with the page. A phone has it in its bar; beside the sidebar it stands where the page
// puts its `PageFilters` or `PageSection`: at the right end of the row above the list it adds to.
const PageAction = createContext<ReactNode>(null);

/** The row of tabs and filters over a settings page's list, with the page's action at its right end. */
export function PageFilters(props: Omit<ComponentProps<typeof Toolbar>, "action" | "ref">) {
  const action = useContext(PageAction);
  return <Toolbar {...props} {...(action ? { action } : {})} />;
}

/**
 * The section a settings page's action adds to, where no row of filters stands over it. `count` stands opposite the action
 * once it is known, and only there: a line of its own that comes with the list would push the list down.
 */
export function PageSection({ count, ...props }: Omit<ComponentProps<typeof Section>, "actions" | "ref"> & { count?: string | undefined }) {
  const actions = useContext(PageAction);
  return <Section spacing="settings" {...props} {...(actions ? { actions, ...(count ? { title: count } : {}) } : {})} />;
}

export function SettingsPage({
  title,
  context,
  actions,
  children,
}: {
  title: string;
  /** Whose page it is, for the browser's tab and history, where "General" alone would be one of three. The page shows its title alone. */
  context?: string | undefined;
  /** What the page is for doing, at most one: `PageFilters` or `PageSection` puts it above the list it adds to. */
  actions?: ReactNode;
  children: ReactNode;
}) {
  usePageTitle(title, context);
  const bar = useBar();
  return (
    <AppFrame.Settings title={title} {...(actions && bar ? { actions } : {})}>
      <PageAction value={bar ? null : actions}>{children}</PageAction>
    </AppFrame.Settings>
  );
}

// The room a row's control takes; a field drops under the text on a phone.
const CONTROLS = {
  field: "h-32 w-240",
  number: "h-32 w-240 sm:w-160 sm:coarse:w-200",
  select: "h-32 w-240",
  button: "h-32 w-64",
  switch: "h-20 w-36",
  value: "w-64",
  id: "w-240",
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
export const headingLoading = <Skeleton shape="word" className="w-96" />;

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
          control={control && <Skeleton shape={control === "value" || control === "id" ? "line" : "control"} className={CONTROLS[control]} />}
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
