import { useRouterState } from "@tanstack/react-router";
import { AppFrame, List, PageHeader, Skeleton } from "@logicplanes/kaeso-ui";
import { pageLabel, settingsOwner } from "./page-label";
import { SettingsLoading } from "./settings-page";
import { t } from "~/i18n";

/** `early`: it stands there before the router would show it, so its bars wait until then (styles.css). */
export function PagePending({ early = false }: { early?: boolean }) {
  const bars = early ? { "data-bars-later": "" } : { "data-bars-at-once": "" };
  // Its page's name stands from the start, so only what is under it still arrives.
  const name = useRouterState({ select: (s) => pageLabel(s.location.pathname) });
  const owner = useRouterState({ select: (s) => settingsOwner(s.location.pathname) });
  const settings = useRouterState({ select: (s) => s.location.pathname.startsWith("/settings/") });
  if (settings)
    return (
      <AppFrame.Settings title={name ?? <Skeleton shape="word" className="w-240 max-w-full" />} place={owner}>
        <div className="contents" {...bars}>
          <SettingsLoading />
        </div>
      </AppFrame.Settings>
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
