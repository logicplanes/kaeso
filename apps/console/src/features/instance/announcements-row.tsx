import type { UseQueryResult } from "@tanstack/react-query";
import { SettingsRow } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { InstanceAnnouncementsView } from "~/api/generated/types";
import { instanceAnnouncementsQuery } from "~/api/queries/announcements";
import { useApiMutation } from "~/auth/mutation";
import { LoadFailed } from "~/features/org/load-failed";
import { t } from "~/i18n";
import { SavedSwitch } from "~/kaeso/saved-switch";
import { switchLoading } from "~/shell/settings-page";
import { toast } from "~/shell/toast";

const name = () => t("instance.announcements.title", "Announcements from Kaeso");
export const announcementsHint = () => t("instance.announcements.hint", "Each person sees news once, when they open Kaeso.");

function text(a: InstanceAnnouncementsView): string {
  switch (a.stopped_by) {
    case "config":
      return t("instance.announcements.offInConfig", "Off in the gateway's configuration (KAESO_ANNOUNCEMENTS).");
    case "update_checks":
      return t("instance.announcements.offWithChecks", "Off while release checks are off in the configuration.");
    case "release_server":
      return t("instance.announcements.offForGitHub", "Off: the release list comes from GitHub, which has none.");
    case "demo":
      return t("instance.announcements.offInDemo", "Off on a demo install.");
    default:
      return a.enabled ? announcementsHint() : t("instance.announcements.offHint", "Nobody sees any, and none are fetched.");
  }
}

function AnnouncementsSwitch({ a }: { a: InstanceAnnouncementsView }) {
  const save = useApiMutation({
    mutationFn: async (enabled: boolean) => data(await api.PATCH("/platform/v1/instance/announcements", { body: { enabled } })),
    answers: instanceAnnouncementsQuery,
    invalidates: [["instance", "announcements"]],
    onSuccess: (now) =>
      toast.success(
        now.enabled
          ? t("instance.announcements.turnedOn", "People see announcements from Kaeso again")
          : t("instance.announcements.turnedOff", "Announcements from Kaeso are off for everyone"),
      ),
  });
  const stopped = a.stopped_by !== null;
  return (
    <SavedSwitch
      aria-label={name()}
      checked={a.enabled && !stopped}
      disabled={stopped}
      {...(stopped ? { disabledReason: text(a) } : {})}
      save={(next) => save.mutateAsync(next)}
    />
  );
}

/** Whether this install fetches and shows what Kaeso's maintainers announce. It stands at once, whenever its answer comes. */
export function AnnouncementsRow({ query }: { query: UseQueryResult<InstanceAnnouncementsView> }) {
  const a = query.data;
  if (!a && query.isError)
    return <LoadFailed size="compact" query={query} title={t("instance.announcements.failed", "The switch for announcements couldn't load")} />;
  return <SettingsRow title={name()} description={a ? text(a) : announcementsHint()} control={a ? <AnnouncementsSwitch a={a} /> : switchLoading} />;
}
