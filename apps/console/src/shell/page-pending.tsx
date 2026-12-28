import { useRouterState } from "@tanstack/react-router";
import { AppFrame, List, PageHeader, Skeleton, Toolbar } from "@logicplanes/kaeso-ui";
import { pageLabel, settingsOwner } from "./page-label";
import { SettingsLoading } from "./settings-page";
import { t } from "~/i18n";

const TABS = ["w-40", "w-64", "w-56"];

/** `early`: it stands there before the router would show it, so its bars wait until then (styles.css). */
export function PagePending({ early = false }: { early?: boolean }) {
  const bars = early ? { "data-bars-later": "" } : { "data-bars-at-once": "" };
  // Its page's name stands from the start, so only what is under it still arrives.
  const name = useRouterState({ select: (s) => pageLabel(s.location.pathname) });
  const owner = useRouterState({ select: (s) => settingsOwner(s.location.pathname) });
  const settings = useRouterState({ select: (s) => s.location.pathname.startsWith("/settings/") });
  // A page that begins with tabs, a search and rows under their places keeps the room for them, so nothing moves down once it is there.
  const tools = useRouterState({ select: (s) => /\/projects\/[^/]+\/tools\/?$/.test(s.location.pathname) && !(s.location.search as { tab?: string }).tab });
  if (settings)
    return (
      <AppFrame.Settings title={name ?? <Skeleton shape="word" className="w-240 max-w-full" />} place={owner}>
        <div className="contents" {...bars}>
          <SettingsLoading />
        </div>
      </AppFrame.Settings>
    );
  if (tools)
    return (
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
  return (
    <>
      <PageHeader start={<AppFrame.MenuButton />} title={name} place={"\u00a0"} />
      <AppFrame.Body padding="list" {...bars}>
        <List aria-label={t("shell.loading", "Loading")} items={[]} loading />
      </AppFrame.Body>
    </>
  );
}
