import { Button, Empty, icons } from "@logicplanes/kaeso-ui";
import { t } from "~/i18n";

/** The shell's notice about a missing part, so that whoever caused it can take it back once the part is there after all. */
export const MISSING_PART = "late-part";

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
