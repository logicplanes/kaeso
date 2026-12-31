import { createContext, useContext, useLayoutEffect, useMemo, useState, type ComponentProps, type ReactNode } from "react";
import { useQuery, type UseQueryOptions, type UseQueryResult } from "@tanstack/react-query";
import { AppFrame, Empty, SettingsGroup, SettingsRow, Section, Skeleton, Tabs, Toolbar } from "@logicplanes/kaeso-ui";
import { handsOver } from "@logicplanes/kaeso-ui/utils";
import { usePageTitle } from "./title";
import { useBar } from "./use-phone";

// A page's one action is named once, with the page. A phone has it in its bar; beside the sidebar it stands at the end of the
// page's first line. While the page is empty it stands in the middle of the empty card, and nowhere else.
const PageAction = createContext<ReactNode>(null);
const Emptiness = createContext<{ action: ReactNode; tell: (empty: boolean) => void }>({ action: null, tell: () => undefined });

/** A line of a settings page that holds a choice or filters instead of a heading; the page's first one ends with its action. */
export function PageFilters(props: Omit<ComponentProps<typeof Toolbar>, "action" | "ref">) {
  const action = useContext(PageAction);
  return <Toolbar {...props} {...(action ? { action } : {})} />;
}

/** What a settings page's action adds to, under a heading. */
export function PageSection({ children, ...props }: Omit<ComponentProps<typeof Section>, "actions" | "ref" | "spacing"> & { title: ReactNode }) {
  const actions = useContext(PageAction);
  return (
    <Section spacing="settings" {...props} {...(actions ? { actions } : {})}>
      <PageAction value={null}>{children}</PageAction>
    </Section>
  );
}

/** A settings page of several parts: the choice between them is its first line. */
export function PageTabs<T extends string>({
  label,
  value,
  onChange,
  tabs,
  children,
}: {
  label: string;
  value: T;
  onChange: (value: T) => void;
  tabs: { value: T; label: string; count?: number | undefined }[];
  children: ReactNode;
}) {
  return (
    <Tabs variant="pill" value={value} onValueChange={(next) => onChange(next as T)}>
      <PageFilters
        tabs={
          <Tabs.List aria-label={label}>
            {tabs.map(({ label: name, ...tab }) => (
              <Tabs.Tab key={tab.value} {...tab}>
                {name}
              </Tabs.Tab>
            ))}
          </Tabs.List>
        }
      />
      <PageAction value={null}>{children}</PageAction>
    </Tabs>
  );
}

/** A settings page, or a part of it, that holds nothing yet: what is missing, what it is good for, and the page's action or `children`. */
export function PageEmpty({ children, ...props }: Pick<ComponentProps<typeof Empty>, "icon" | "title" | "description"> & { children?: ReactNode }) {
  const { action, tell } = useContext(Emptiness);
  useLayoutEffect(() => {
    tell(true);
    return () => tell(false);
  }, [tell]);
  return <Empty ref={handsOver} size="card" {...props} actions={children ?? action} />;
}

/** While a settings page doesn't know yet whether it holds anything: its action comes with the answer, in the line or in the empty card, and never moves. */
export function PageWaits() {
  const { tell } = useContext(Emptiness);
  useLayoutEffect(() => {
    tell(true);
    return () => tell(false);
  }, [tell]);
  return null;
}

/** What a settings page begins with where that is larger than a line, such as the version that runs. */
export function PageHead({ children }: { children: ReactNode }) {
  return (
    // The room stands within: the apps for Mac take a page's first margin away.
    <div data-settings-top="" className="-mb-4 grid">
      <div className="mt-24 min-w-0">{children}</div>
    </div>
  );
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
  /** What the page is for doing, at most one: it stands at the end of the first line, or in the empty card. */
  actions?: ReactNode;
  children: ReactNode;
}) {
  usePageTitle(title, context);
  const bar = useBar();
  const [empty, tell] = useState(false);
  const shown = empty ? null : actions;
  const emptiness = useMemo(() => ({ action: actions, tell }), [actions]);
  return (
    <AppFrame.Settings title={title} {...(shown && bar ? { actions: shown } : {})}>
      <Emptiness value={emptiness}>
        <PageAction value={bar ? null : shown}>{children}</PageAction>
      </Emptiness>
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

/** A switch whose answer isn't there yet, in a row that already stands. */
export const switchLoading = <Skeleton shape="control" className={CONTROLS.switch} />;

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

export interface Fact {
  label: string;
  value: ReactNode;
  detail?: string | undefined;
}

/** Figures on a settings page, each on a row of its card: what it is, what it means, and how much. */
export function FactRows({ items, loading, "aria-label": label }: { items: Fact[]; loading: boolean; "aria-label": string }) {
  return (
    <SettingsGroup aria-label={label} aria-busy={loading || undefined}>
      {items.map((f) => (
        <SettingsRow
          key={f.label}
          title={f.label}
          description={loading ? <Skeleton shape="word" className="w-96" /> : f.detail}
          value={loading ? <Skeleton shape="word" className="w-64" /> : f.value}
        />
      ))}
    </SettingsGroup>
  );
}

/**
 * Whether a list that shows its active entries first has none of any kind, so there is nothing to choose between either.
 * Every entry is asked for only once there is no active one; until that answer is in, `unsure`.
 */
export function useNothingAtAll<T, K extends readonly unknown[]>(
  active: Pick<UseQueryResult<T[]>, "data">,
  onlyActive: boolean,
  every: UseQueryOptions<T[], Error, T[], K>,
): { none: boolean; unsure: boolean } {
  const bare = onlyActive && active.data?.length === 0;
  const all = useQuery({ ...every, enabled: bare });
  return { none: bare && all.data?.length === 0, unsure: bare && all.isPending };
}
