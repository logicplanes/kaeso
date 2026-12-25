import { Button, Empty, icons } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";

/** Stands where a part that is a page's whole content couldn't load; a notice alone would leave the page blank. */
export function MissingPart() {
  return (
    <Empty
      size="lg"
      tone="error"
      icon={icons.warning}
      title={t("shell.late.title", "Part of the console couldn't load")}
      description={t("shell.late.description", "Kaeso may have been updated since you opened it.")}
      actions={<Button onClick={() => window.location.reload()}>{t("shell.late.reload", "Reload")}</Button>}
    />
  );
}
