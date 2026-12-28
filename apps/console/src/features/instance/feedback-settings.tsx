import { api, data } from "~/api/client";
import type { InstanceFeedbackView } from "~/api/generated/types";
import { instanceFeedbackQuery } from "~/api/queries/instance";
import { useApiMutation } from "~/auth/mutation";
import { toast } from "~/shell/toast";
import { t } from "~/i18n";
import { SavedSwitch } from "~/kaeso/saved-switch";

export function feedbackText(f: InstanceFeedbackView): string {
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

export function FeedbackSwitch({ f }: { f: InstanceFeedbackView }) {
  const save = useApiMutation({
    mutationFn: async (enabled: boolean) => data(await api.PATCH("/platform/v1/instance/feedback", { body: { enabled } })),
    answers: instanceFeedbackQuery,
    invalidates: [["instance", "feedback"], ["session"]],
    onSuccess: (v) =>
      toast.success(
        v.enabled
          ? t("instance.feedback.turnedOn", "People can send feedback again")
          : t("instance.feedback.turnedOff", "Send feedback is hidden for everyone"),
      ),
  });
  const stopped = f.stopped_by !== null;
  return (
    <SavedSwitch
      aria-label={t("instance.feedback.title", "Feedback from the console")}
      checked={f.enabled && !stopped}
      disabled={stopped}
      {...(stopped ? { disabledReason: feedbackText(f) } : {})}
      save={(next) => save.mutateAsync(next)}
    />
  );
}
