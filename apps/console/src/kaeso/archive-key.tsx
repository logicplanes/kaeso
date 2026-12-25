import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { Named } from "./named";

/** What archiving this key takes with it: whether something still uses it is what decides. */
export function archiveKeyHint(k: { name: string; last_used_at?: string | null }) {
  const name = <Named>{k.name}</Named>;
  return (
    <>
      {k.last_used_at
        ? tRich("kaeso.archiveKey.used", "{name} was used {when}; apps that use it stop working at once.", { name, when: formatRelative(k.last_used_at) })
        : tRich("kaeso.archiveKey.unused", "No use of {name} is recorded yet; apps that use it stop working at once.", { name })}{" "}
      {t("kaeso.archiveKey.forGood", "This can't be undone; its history stays.")}
    </>
  );
}
