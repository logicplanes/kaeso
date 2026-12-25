import { useQuery } from "@tanstack/react-query";
import { Link, Section, SettingsGroup, SettingsRow, Status, Switch, Text } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { InstanceFeedbackView } from "~/api/generated/types";
import { instanceFeedbackQuery } from "~/api/queries/instance";
import { useApiMutation } from "~/auth/mutation";
import { docsPage } from "~/format/docs";
import { LoadFailed } from "~/features/org/load-failed";
import { RowsLoading } from "~/shell/settings-page";
import { toast } from "~/shell/toast";
import { t } from "~/i18n";

const FEEDBACK_DOCS = "/self-hosting/feedback";

function switchText(f: InstanceFeedbackView): string {
  switch (f.stopped_by) {
    case "config":
      return t("instance.feedback.offInConfig", "Off in the gateway's configuration (KAESO_FEEDBACK).");
    case "update_checks":
      return t("instance.feedback.offWithChecks", "Off while release checks are off in the gateway's configuration.");
    case "release_server":
      return t("instance.feedback.offForGitHub", "Off: the release list comes from GitHub, which takes no feedback.");
    case "demo":
      return t("instance.feedback.offInDemo", "Off on a demo install.");
    default:
      return f.enabled
        ? t("instance.feedback.onHint", "In the account menu; this install signs and sends it.")
        : t("instance.feedback.offHint", "Hidden from everyone's account menu.");
  }
}

export function FeedbackSettings() {
  const query = useQuery(instanceFeedbackQuery);
  const f = query.data;
  return (
    <Section
      spacing="settings"
      title={t("instance.feedback.title", "Feedback from the console")}
      description={t("instance.feedback.hint", "Signed-in people can send Kaeso's maintainers problems and ideas.")}
      actions={
        <Link href={docsPage(FEEDBACK_DOCS)} external variant="quiet">
          {t("instance.feedback.docs", "What feedback sends")}
        </Link>
      }
    >
      {query.isError && !f ? (
        <LoadFailed query={query} title={t("instance.feedback.failed", "The feedback settings couldn't load")} />
      ) : !f ? (
        <RowsLoading
          rows={[
            {
              title: t("instance.feedback.allow", "Let people send feedback"),
              hint: t("instance.feedback.onHint", "In the account menu; this install signs and sends it."),
              control: "switch",
            },
            {
              title: t("instance.feedback.key", "Signing key"),
              hint: t("instance.feedback.keyHint", "Made at the first feedback; it signs what people send."),
              control: "value",
            },
            { title: t("instance.feedback.lastSent", "Last sent"), control: "value" },
          ]}
        />
      ) : (
        <FeedbackRows f={f} />
      )}
    </Section>
  );
}

function FeedbackRows({ f }: { f: InstanceFeedbackView }) {
  const save = useApiMutation({
    mutationFn: async (enabled: boolean) => data(await api.PATCH("/platform/v1/instance/feedback", { body: { enabled } })),
    invalidates: [["instance", "feedback"], ["session"]],
    onSuccess: (v) =>
      toast.success(
        v.enabled
          ? t("instance.feedback.turnedOn", "People can send feedback again")
          : t("instance.feedback.turnedOff", "Send feedback is hidden for everyone"),
      ),
  });
  const on = save.isPending && save.variables !== undefined ? save.variables : f.enabled;
  const stopped = f.stopped_by !== null;
  return (
    <SettingsGroup>
      <SettingsRow
        title={t("instance.feedback.allow", "Let people send feedback")}
        description={switchText(f)}
        control={
          <Switch
            aria-label={t("instance.feedback.allow", "Let people send feedback")}
            checked={on && !stopped}
            disabled={stopped || save.isPending}
            onCheckedChange={(next) => save.mutate(next)}
          />
        }
      />
      <SettingsRow
        title={t("instance.feedback.key", "Signing key")}
        description={t("instance.feedback.keyHint", "Made at the first feedback; it signs what people send.")}
        control={
          f.key ? (
            <Text mono variant="caption" weight="regular" tone="secondary">
              {f.key.fingerprint}
            </Text>
          ) : (
            <Status tone="neutral">{t("instance.feedback.noKey", "Not made yet")}</Status>
          )
        }
      />
      <SettingsRow
        title={t("instance.feedback.lastSent", "Last sent")}
        control={<Status tone="neutral">{f.last_sent_at ? formatDate(f.last_sent_at, { time: true }) : t("instance.feedback.never", "Not yet")}</Status>}
      />
    </SettingsGroup>
  );
}
