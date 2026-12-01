import { AppFrame, List, PageHeader } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";

export function PagePending() {
  return (
    <>
      <PageHeader start={<AppFrame.MenuButton />} />
      <AppFrame.Body padding="list">
        <List aria-label={t("shell.loading", "Loading")} items={[]} loading />
      </AppFrame.Body>
    </>
  );
}
