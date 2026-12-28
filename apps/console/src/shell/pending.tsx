import { Loader } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";
import { PublicPage } from "./public-page";

export function SessionPending() {
  return (
    <PublicPage title={t("shell.opening", "Opening Kaeso…")} legal={false}>
      <Loader size="lg" label={t("shell.loadingSession", "Loading your session")} hideLabel className="self-center" />
    </PublicPage>
  );
}
