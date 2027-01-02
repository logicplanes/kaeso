import type { ReactNode } from "react";
import { AppFrame, List, PageHeader, Skeleton, Toolbar } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { SettingsLoading } from "./settings-page";
import { useBar } from "./use-phone";

const TABS = ["w-40", "w-64", "w-56"];

interface Shape {
  name: ReactNode;
  /** What says when the bars come (styles.css). */
  bars: Record<string, string>;
}

export const SettingsShape = ({ name, bars }: Shape) => (
  <AppFrame.Settings title={name ?? <Skeleton shape="word" className="w-240 max-w-full" />}>
    <div className="contents" {...bars}>
      <SettingsLoading />
    </div>
  </AppFrame.Settings>
);

// Built like the tabs it stands for and as tall, since a phone moves their inner line onto the gutter.
const tabLine = (bars: Shape["bars"]) => (
  <div className="ms-12" {...bars}>
    <div className="flex gap-24">
      {TABS.map((w) => (
        <Skeleton key={w} shape="line" className={`my-10 ${w}`} />
      ))}
    </div>
  </div>
);

const filterLine = (bars: Shape["bars"]) => (
  <Toolbar aria-hidden>
    <div className="contents" {...bars}>
      <Skeleton shape="field" className="w-240 max-sm:flex-1" />
    </div>
  </Toolbar>
);

/** A page that begins with tabs, a search and rows under their places keeps the room for them, so nothing moves down once it is there. */
export const ToolsShape = ({ name, bars }: Shape) => (
  <>
    <PageHeader start={<AppFrame.MenuButton />} title={name} place={"\u00a0"} tabs={tabLine(bars)} />
    <AppFrame.Body padding="list" top={filterLine(bars)} {...bars}>
      <List aria-label={t("shell.loading", "Loading")} groups={[]} loading headings={{ title: "" }} ghost={{ marks: true, end: true, subtitle: false }} />
    </AppFrame.Body>
  </>
);

/** A list's page with what it `has`, as page-pending.tsx says for each. index.html draws the same before any code is in. */
export function ListShape({ name, bars, has }: Shape & { has: string[] }) {
  // Beside the sidebar the tabs stand on the name's own line, where nothing waits for them.
  const tabs = useBar() && has.includes("tabs");
  return (
    <>
      <PageHeader start={<AppFrame.MenuButton />} title={name} place={"\u00a0"} {...(tabs ? { tabs: tabLine(bars) } : {})} />
      <AppFrame.Body padding="list" top={has.includes("filters") && filterLine(bars)} {...bars}>
        {has.includes("rows") ? (
          <List
            aria-label={t("shell.loading", "Loading")}
            {...(has.includes("group") ? { groups: [] } : { items: [] })}
            {...(has.includes("head") ? { headings: { title: "", phone: "\u00a0" } } : {})}
            ghost={{ leading: has.includes("marks") }}
            loading
          />
        ) : (
          <p role="status" className="sr-only">
            {t("shell.loading", "Loading")}
          </p>
        )}
      </AppFrame.Body>
    </>
  );
}
