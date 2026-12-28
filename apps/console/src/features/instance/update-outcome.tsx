import { CodeBlock, Collapsible, Status, Text } from "@logicplanes/kaeso-ui";
import type { UpdateJobView, UpdatesView } from "~/api/generated/types";
import { firstSentence } from "~/kaeso/release/brief";
import { Dot } from "~/kaeso/release/check-line";
import { t } from "~/i18n";
import { installsByItself } from "./update-status";
import { DELETE_UNUSED_IMAGES, endedOnFullDisk, jobResult, reasonText } from "./update-words";

// Goes on after a colon: English begins small there, German keeps its capital.
const inSentence = (text: string) => text.replace(/[.。]$/, "").replace(/^(The|This|Your) /, (first) => first.toLowerCase());

/** "Rolled back: the new version didn't start", in one line. */
export function endedText(j: UpdateJobView): string {
  const { label, detail } = jobResult(j);
  return detail ? t("instance.updates.endedWhy", "{result}: {why}", { result: label, why: inSentence(firstSentence(detail)) }) : label;
}

/** The line under the versions once an update has ended badly: how, and which version runs, since that is what one asks first. */
export function OutcomeLine({ job: j, current }: { job: UpdateJobView; current: string }) {
  const result = jobResult(j);
  const says =
    j.state === "failed"
      ? t("instance.updates.runsOn", "{version} runs on, unchanged", { version: j.from })
      : j.state === "rolled_back"
        ? t("instance.updates.runsAgain", "{version} runs again, unchanged", { version: j.from })
        : j.state === "succeeded"
          ? null
          : t("instance.updates.runsNow", "{version} runs now", { version: current });
  return (
    <>
      <Status tone={result.tone === "danger" ? "danger" : "warning"}>
        {j.state === "succeeded" ? t("instance.updates.leftToDo", "One step is left") : result.label}
      </Status>
      {says && (
        <>
          <Dot />
          <span>{says}</span>
        </>
      )}
    </>
  );
}

function toDo(j: UpdateJobView, u: UpdatesView): string | null {
  switch (j.state) {
    case "succeeded":
      return t("instance.updates.composeByHand", "Download the compose.yaml of Kaeso {version} over the install's.", { version: j.to });
    case "failed":
      return null;
    case "rolled_back":
      if (!u.latest) return null;
      return installsByItself(u) || !u.can_apply
        ? t("instance.updates.onceOrWait", "Update once with the installer, or wait for the next release.")
        : t("instance.updates.againOrOnce", "Try again, update once with the installer, or wait for the next release.");
    case "rollback_failed":
      return t("instance.updates.rollbackFailedHint", "The previous version didn't start again; follow the upgrade guide to recover.");
    default:
      return j.reason === "migrated"
        ? t("instance.updates.needsAttentionHint", "So Kaeso {version} wasn't started again; follow the upgrade guide.", { version: j.from })
        : t("instance.updates.attentionHint", "Kaeso needs someone to look at its containers; the detail below says what happened.");
  }
}

/** Why an update ended the way it did, and what to do about it. */
export function UpdateOutcome({ job: j, u }: { job: UpdateJobView; u: UpdatesView }) {
  const reason = reasonText(j.reason, j.detail) ?? t("instance.updates.whyUnknown", "The update didn't finish.");
  const why = firstSentence(reason);
  const more = [reason.slice(why.length).trim(), toDo(j, u)].filter(Boolean).join(" ");
  return (
    <>
      <div className="flex flex-col gap-4">
        <Text weight="medium">{why.replace(/[.。]$/, "")}</Text>
        {more && (
          <Text tone="secondary" className="text-pretty">
            {more}
          </Text>
        )}
      </div>
      {endedOnFullDisk(j) && (
        <CodeBlock title={t("instance.updates.onServer", "On the server")} lang="bash" code={DELETE_UNUSED_IMAGES} collapseAfter={0} wrap />
      )}
    </>
  );
}

export function UpdaterSaid({ detail }: { detail: string }) {
  return (
    <Collapsible
      flush
      className="-my-10"
      title={
        <Text variant="small" tone="secondary">
          {t("instance.updates.updaterSaid", "What the updater said")}
        </Text>
      }
    >
      <Text mono variant="small" tone="secondary" className="wrap-anywhere">
        {detail}
      </Text>
    </Collapsible>
  );
}
