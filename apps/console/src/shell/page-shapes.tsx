import type { ReactNode } from "react";
import { AppFrame, List, PageHeader, Skeleton, Toolbar } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { SettingsLoading } from "./settings-page";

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

/** A page that begins with tabs, a search and rows under their places keeps the room for them, so nothing moves down once it is there. */
export const ToolsShape = ({ name, bars }: Shape) => (
  <>
    <PageHeader
      start={<AppFrame.MenuButton />}
      title={name}
      place={"\u00a0"}
      tabs={
        <div className="flex items-center gap-24 ms-12" {...bars}>
          {TABS.map((w) => (
            <Skeleton key={w} shape="line" className={w} />
          ))}
        </div>
      }
    />
    <AppFrame.Body
      padding="list"
      top={
        <Toolbar aria-hidden>
          <div className="contents" {...bars}>
            <Skeleton shape="field" className="w-240 max-sm:flex-1" />
          </div>
        </Toolbar>
      }
      {...bars}
    >
      <List aria-label={t("shell.loading", "Loading")} groups={[]} loading headings={{ title: "" }} ghost={{ marks: true, end: true, subtitle: false }} />
    </AppFrame.Body>
  </>
);

export const Rows = () => <List aria-label={t("shell.loading", "Loading")} items={[]} loading />;
