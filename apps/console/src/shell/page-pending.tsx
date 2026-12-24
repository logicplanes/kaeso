import { useRouterState } from "@tanstack/react-router";
import { AppFrame, List, PageHeader, Skeleton } from "@logicplanes/kaeso-ui";
import { SettingsLoading } from "./settings-page";
import { t } from "~/i18n";

export function PagePending() {
  const settings = useRouterState({ select: (s) => s.location.pathname.startsWith("/settings/") });
  if (settings)
    return (
      <AppFrame.Settings title={<Skeleton shape="line" className="my-8 w-240" />}>
        <SettingsLoading />
      </AppFrame.Settings>
    );
  return (
    <>
      <PageHeader start={<AppFrame.MenuButton />} />
      <AppFrame.Body padding="list">
        <List aria-label={t("shell.loading", "Loading")} items={[]} loading />
      </AppFrame.Body>
    </>
  );
}
