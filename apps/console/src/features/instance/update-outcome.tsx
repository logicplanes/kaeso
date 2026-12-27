import { Banner, Text } from "@logicplanes/kaeso-ui";
import type { UpdateJobView } from "~/api/generated/types";
import { t } from "~/i18n";
import { jobResult, reasonText } from "./update-words";

export type Retry = "window" | "update-now" | null;

export function UpdateOutcome({ job: j, retry, className }: { job: UpdateJobView; retry: Retry; className?: string }) {
  const result = jobResult(j);
  return (
    <Banner
      className={className}
      tone={result.tone === "danger" ? "danger" : "warning"}
      title={j.state === "succeeded" ? t("instance.updates.leftToDo", "One step is left") : result.label}
    >
      <span className="flex flex-col gap-8">
        <span>{reasonText(j.reason, j.detail) ?? t("instance.updates.whyUnknown", "The update didn't finish.")}</span>
        {j.state === "succeeded" && (
          <span>{t("instance.updates.composeByHand", "Download the compose.yaml of Kaeso {version} over the install's.", { version: j.to })}</span>
        )}
        {j.state === "failed" && retry === "update-now" && <span>{t("instance.updates.tryAgain", "Nothing changed; Update now tries again.")}</span>}
        {j.state === "failed" && retry === "window" && <span>{t("instance.updates.windowRetries", "The next update window tries again.")}</span>}
        {j.state === "rolled_back" && (
          <span>
            {t("instance.updates.rolledBackHint", "Kaeso {version} runs again, unchanged.", { version: j.from })}
            {retry === "window" && <> {t("instance.updates.windowSkips", "The update window skips this release; a newer one installs as usual.")}</>}
          </span>
        )}
        {j.state === "rollback_failed" && (
          <span>{t("instance.updates.rollbackFailedHint", "The previous version didn't start again; follow the upgrade guide to recover.")}</span>
        )}
        {j.state === "needs_attention" && j.reason !== "migrated" && (
          <span>{t("instance.updates.attentionHint", "Kaeso needs someone to look at its containers; the detail below says what happened.")}</span>
        )}
        {j.state === "needs_attention" && j.reason === "migrated" && (
          <span>
            {t(
              "instance.updates.needsAttentionHint",
              "The new gateway may have migrated the database, so Kaeso {version} wasn't started again; follow the upgrade guide.",
              { version: j.from },
            )}
          </span>
        )}
        {j.detail && (
          <Text mono variant="small" className="wrap-anywhere">
            {j.detail}
          </Text>
        )}
      </span>
    </Banner>
  );
}
