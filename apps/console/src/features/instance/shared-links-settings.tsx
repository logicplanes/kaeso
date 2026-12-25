import { SettingsGroup, SettingsRow, Section } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { SettingsView } from "~/api/generated/types";
import { instanceSettingsQuery } from "~/api/queries/instance";
import { useApiMutation } from "~/auth/mutation";
import { toast } from "~/shell/toast";
import { t } from "~/i18n";
import { SavedSwitch } from "~/kaeso/saved-switch";

type Change = { shared_links?: boolean; share_mark?: boolean };

export function SharedLinksSettings({ settings }: { settings: SettingsView }) {
  const save = useApiMutation({
    mutationFn: async (body: Change) => data(await api.PATCH("/platform/v1/instance/settings", { body })),
    answers: instanceSettingsQuery,
    invalidates: [["instance"]],
    onSuccess: (_s, body) =>
      toast.success(
        body.shared_links === undefined
          ? t("instance.shareMarkSaved", "Shared pages updated")
          : body.shared_links
            ? t("instance.sharedLinksOn", "Organizations can share links")
            : t("instance.sharedLinksOff", "Shared links are off"),
      ),
  });
  return (
    <Section
      spacing="settings"
      title={t("instance.sharedLinks", "Shared links")}
      description={t("instance.sharedLinksHint", "Read-only links to usage that organizations make for people without an account.")}
    >
      <SettingsGroup>
        <SettingsRow
          title={t("instance.allowSharedLinks", "Allow shared links")}
          description={t("instance.allowSharedLinksHint", "Off, every link stops working and none can be made.")}
          control={
            <SavedSwitch
              aria-label={t("instance.allowSharedLinks", "Allow shared links")}
              checked={settings.shared_links}
              save={(on) => save.mutateAsync({ shared_links: on })}
            />
          }
        />
        <SettingsRow
          title={t("instance.shareMark", "Made with Kaeso")}
          description={t("instance.shareMarkHint", "A small mark at the foot of every shared page.")}
          control={
            <SavedSwitch
              aria-label={t("instance.shareMark", "Made with Kaeso")}
              checked={settings.share_mark}
              save={(on) => save.mutateAsync({ share_mark: on })}
            />
          }
        />
      </SettingsGroup>
    </Section>
  );
}
