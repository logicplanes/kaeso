import { formatDate, formatNumber } from "@logicplanes/kaeso-ui/format";
import type { UpdateJobView } from "~/api/generated/types";
import { t } from "~/i18n";

export const UPDATER_DOCS = "https://docs.kaeso.app/self-hosting/upgrades#the-updater";
export const BACKUP_DOCS = "https://docs.kaeso.app/self-hosting/backups";
export const REPOSITORY = "https://github.com/logicplanes/kaeso";

const STARS_SHOWN_FROM = 100;

export function starsText(stars: number | null | undefined): string | null {
  if (stars === null || stars === undefined || stars < STARS_SHOWN_FROM) return null;
  return formatNumber(stars, { notation: "compact", maximumFractionDigits: 1 });
}

export const STEPS = ["verifying", "downloading", "switching", "migrating", "online"] as const;

export type Tone = "success" | "warning" | "danger" | "info" | "neutral";

export function stepLabel(step: string): string {
  switch (step) {
    case "downloading":
      return t("instance.updates.stepDownloading", "Download the images");
    case "verifying":
      return t("instance.updates.stepVerifying", "Check the signatures");
    case "switching":
      return t("instance.updates.stepSwitching", "Switch to the new version");
    case "migrating":
      return t("instance.updates.stepMigrating", "Migrate the database");
    default:
      return t("instance.updates.stepOnline", "Back online");
  }
}

const ANSWERS_AGAIN = /it answers again at (\d{4}-\d{2}-\d{2}T\S+)$/;

// Docker says so when it pulls an image, and the updater when it writes down how far it is, whichever comes first.
const diskFull = (detail?: string | null) => /no space left on device/i.test(detail ?? "");

export const DELETE_UNUSED_IMAGES = "docker image prune --all";

export const endedOnFullDisk = (job: UpdateJobView) => (job.reason === "pull_failed" || job.reason === "state_unwritable") && diskFull(job.detail);

const diskFullText = () =>
  t(
    "instance.updates.whyDiskFull",
    "Docker's disk is full. Free some space there: this command deletes the images no container uses, also those of other programs.",
  );

const withDisk = (what: string, detail?: string | null) => (diskFull(detail) ? `${what} ${diskFullText()}` : what);

export function reasonText(reason: string | null | undefined, detail?: string | null): string | null {
  switch (reason) {
    case null:
    case undefined:
      return null;
    case "manifest_unavailable":
      return t("instance.updates.whyManifest", "The release's files couldn't be downloaded from GitHub.");
    case "manifest_invalid":
      return t("instance.updates.whyInvalid", "The release's manifest isn't valid, so nothing was installed.");
    case "manual_steps":
      return t("instance.updates.whyManual", "The release asks for steps by hand; follow the upgrade guide.");
    case "major":
      return t("instance.updates.whyMajor", "The release is a new major version; follow the upgrade guide.");
    case "not_newer":
      return t("instance.updates.whyNotNewer", "This version runs already.");
    case "updater_outdated":
      return t("instance.updates.whyOutdated", "The updater is too old for this release; update once with the installer.");
    case "compose_changed":
      return t("instance.updates.whyCompose", "Your Compose files have changes the updater can't apply; follow the detail or update with the installer.");
    case "compose_unwritable":
      return t("instance.updates.whyUnwritable", "The updater couldn't write compose.yaml.");
    case "services_not_found":
      return t("instance.updates.whyServices", "The updater couldn't find the gateway and console containers.");
    case "pull_failed":
      return withDisk(t("instance.updates.whyPull", "The new images couldn't be downloaded."), detail);
    case "unverified":
      return t("instance.updates.whyUnverified", "The release's signatures didn't check out, so nothing was installed.");
    case "rate_limited": {
      const again = ANSWERS_AGAIN.exec(detail ?? "")?.[1];
      return again
        ? t("instance.updates.whyLimitedUntil", "GitHub takes no more requests from this server until {time}, so the release couldn't be checked.", {
            time: formatDate(again, { time: true }),
          })
        : t("instance.updates.whyLimited", "GitHub takes no more requests from this server for now, so the release couldn't be checked.");
    }
    case "docker_unavailable":
      return t("instance.updates.whyDocker", "The updater couldn't reach Docker.");
    case "unhealthy":
      return t("instance.updates.whyUnhealthy", "The new version didn't start.");
    case "interrupted":
      return t("instance.updates.whyInterrupted", "The update was interrupted.");
    case "install_unknown":
      return t("instance.updates.whyInstall", "The updater doesn't know the install's folder; set KAESO_DIR in .env.");
    case "updater_unreachable":
      return t("instance.updates.whyUnreachable", "The updater couldn't be reached.");
    case "updater_refused":
      return t("instance.updates.whyRefused", "The updater refused the update; its logs say why.");
    case "migrated":
      return t("instance.updates.whyMigrated", "The new gateway didn't start and may have migrated the database.");
    case "state_unwritable":
      return withDisk(t("instance.updates.whyState", "The updater couldn't save its progress, so it didn't start."), detail);
    default:
      return reason;
  }
}

export function jobResult(job: UpdateJobView): { tone: Tone; label: string; detail: string | null } {
  const detail = reasonText(job.reason, job.detail);
  switch (job.state) {
    case "running":
      return { tone: "info", label: t("instance.updates.stateRunning", "Installing"), detail: null };
    case "succeeded":
      return { tone: detail ? "warning" : "neutral", label: t("instance.updates.stateSucceeded", "Updated"), detail };
    case "needs_attention":
      return { tone: "danger", label: t("instance.updates.stateNeedsAttention", "Needs attention"), detail };
    case "rolled_back":
      return { tone: "warning", label: t("instance.updates.stateRolledBack", "Rolled back"), detail };
    case "rollback_failed":
      return { tone: "danger", label: t("instance.updates.stateRollbackFailed", "Rollback failed"), detail };
    // The old version runs on unharmed: red is for an install that is down.
    default:
      return { tone: "warning", label: t("instance.updates.stateFailed", "Not installed"), detail };
  }
}

const CHECK_ERRORS: readonly [RegExp, (m: RegExpExecArray) => string][] = [
  [
    /^(.+) cannot be reached \((timed out|no connection|request failed)\)$/,
    (m) =>
      t("instance.updates.checkUnreachable", "{host} can't be reached: {cause}", {
        host: String(m[1]),
        cause:
          m[2] === "timed out"
            ? t("instance.updates.causeTimeout", "it took too long to answer")
            : m[2] === "no connection"
              ? t("instance.updates.causeNoConnection", "no connection")
              : t("instance.updates.causeFailed", "the request failed"),
      }),
  ],
  [/^(.+) refused more requests for now$/, (m) => t("instance.updates.checkRateLimited", "{host} refuses more requests for now", { host: String(m[1]) })],
  [/^(.+) answered (\d+)$/, (m) => t("instance.updates.checkStatus", "{host} answered {status}", { host: String(m[1]), status: String(m[2]) })],
  [
    /^the release list from (.+?) does not parse: .+$/s,
    (m) => t("instance.updates.checkUnreadable", "The release list from {host} can't be read", { host: String(m[1]) }),
  ],
  [
    /^the release list from (.+) is larger than 4 MiB$/,
    (m) => t("instance.updates.checkTooLarge", "The release list from {host} is larger than 4 MiB", { host: String(m[1]) }),
  ],
  [/^no HTTP client$/, () => t("instance.updates.checkNoClient", "The gateway couldn't set up its HTTP client")],
];

export function checkErrorText(error: string): string {
  for (const [pattern, text] of CHECK_ERRORS) {
    const match = pattern.exec(error);
    if (match) return text(match);
  }
  return error;
}
