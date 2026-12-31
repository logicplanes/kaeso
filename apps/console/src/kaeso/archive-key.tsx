import type { ReactNode } from "react";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { locale, t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { Named } from "./named";

/** What archiving this key takes with it: whether something still uses it is what decides. */
export function archiveKeyHint(k: { name: string; last_used_at?: string | null }, limits: number | undefined) {
  const name = <Named>{k.name}</Named>;
  return withLimits(
    k.last_used_at
      ? tRich("kaeso.archiveKey.used", "{name} was used {when}; apps that use it stop working at once.", { name, when: formatRelative(k.last_used_at) })
      : tRich("kaeso.archiveKey.unused", "No use of {name} is recorded yet; apps that use it stop working at once.", { name }),
    limits,
    t("kaeso.archiveKey.final", "This can't be undone; its history stays."),
  );
}

export function archiveTokenHint(name: string, limits: number | undefined) {
  return withLimits(
    tRich("kaeso.archiveKey.token", "Apps that sign in through {name} stop at once.", { name: <Named>{name}</Named> }),
    limits,
    t("kaeso.archiveKey.history", "Its history stays."),
  );
}

// The key's own limits go with it: how many, where the page knows it.
function withLimits(stops: ReactNode, count: number | undefined, stays: string) {
  const gap = locale() === "zh-CN" ? "" : " ";
  const limits =
    count === undefined
      ? t("kaeso.archiveKey.limits", "Its limits go with it.")
      : count > 0 && t("kaeso.archiveKey.countedLimits", "{count, plural, one {Its limit goes} other {Its # limits go}} with it.", { count });
  return (
    <>
      {stops}
      {limits && gap + limits}
      {gap + stays}
    </>
  );
}
