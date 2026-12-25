import { useRouterState } from "@tanstack/react-router";
import { AppFrame, List, PageHeader, Skeleton } from "@logicplanes/kaeso-ui";
import { pageLabel } from "./page-label";
import { SettingsLoading } from "./settings-page";
import { t } from "~/i18n";

export function PagePending() {
  // Its page's name stands from the start, so only what is under it still arrives.
  const name = useRouterState({ select: (s) => pageLabel(s.location.pathname) });
  const settings = useRouterState({ select: (s) => s.location.pathname.startsWith("/settings/") });
  if (settings)
    return (
      <AppFrame.Settings title={name ?? <Skeleton shape="line" className="my-8 w-240" />}>
        <div className="contents" data-bars-at-once="">
          <SettingsLoading />
        </div>
      </AppFrame.Settings>
    );
  return (
    <>
      <PageHeader start={<AppFrame.MenuButton />} title={name} place={"\u00a0"} />
      <AppFrame.Body padding="list" data-bars-at-once="">
        <List aria-label={t("shell.loading", "Loading")} items={[]} loading />
      </AppFrame.Body>
    </>
  );
}
