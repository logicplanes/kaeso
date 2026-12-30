import { useState } from "react";
import { Icon, Spinner, Text, VisuallyHidden, icons } from "@logicplanes/kaeso-ui";
import { formatDuration } from "@logicplanes/kaeso-ui/format";
import type { UpdateJobView } from "~/api/generated/types";
import { Dot, useNow } from "~/kaeso/release/check-line";
import { t } from "~/i18n";
import { STEPS, stepLabel } from "./update-words";

// The gateway says which step runs, not since when: the first began with the update, a later one when this page saw the
// step change. One that already ran when the page opened has no time of its own.
function useStepSince(job: UpdateJobView, now: number): number | null {
  const start = () => (job.step === STEPS[0] ? Date.parse(job.started_at) : null);
  const [seen, setSeen] = useState(() => ({ job: job.id, step: job.step, since: start() }));
  if (seen.job !== job.id || seen.step !== job.step) setSeen({ job: job.id, step: job.step, since: seen.job === job.id ? now : start() });
  return seen.since;
}

// Kaeso is reached again, and the update ends once the earlier gateway has finished its open requests.
const runningLabel = (step: (typeof STEPS)[number]) =>
  step === "online" ? t("instance.updates.stepHandingOver", "Online. The last open answers are finishing.") : stepLabel(step);

/** The steps of a running update, in the order they run; the one that runs says for how long. */
export function UpdateSteps({ job }: { job: UpdateJobView }) {
  const now = useNow(1_000);
  const since = useStepSince(job, now);
  const at = STEPS.indexOf(job.step as (typeof STEPS)[number]);
  const running = STEPS[at];
  return (
    <>
      <ol aria-label={t("instance.updates.steps", "Steps")} className="my-8 flex flex-col gap-16">
        {STEPS.map((step, i) => {
          const runs = i === at;
          return (
            <li key={step} {...(runs ? { "aria-current": "step" as const } : {})} className="flex items-center gap-12">
              <Text tone="secondary" className="flex w-20 shrink-0 justify-center">
                {i < at ? <Icon icon={icons.check} size="sm" /> : runs ? <Spinner size="sm" /> : <Dot />}
              </Text>
              <Text weight={runs ? "medium" : "regular"} tone={runs ? "default" : i < at ? "secondary" : "tertiary"}>
                {runs ? runningLabel(step) : stepLabel(step)}
              </Text>
              <VisuallyHidden>
                {i < at
                  ? t("instance.updates.stepDone", "Done")
                  : runs
                    ? t("instance.updates.stepNow", "In progress")
                    : t("instance.updates.stepWaiting", "Waiting")}
              </VisuallyHidden>
              {runs && since !== null && (
                <Text tone="secondary" tabular className="ms-auto">
                  {formatDuration(Math.max(1, Math.floor((now - since) / 1_000)) * 1_000)}
                </Text>
              )}
            </li>
          );
        })}
      </ol>
      <VisuallyHidden role="status">{running ? runningLabel(running) : ""}</VisuallyHidden>
    </>
  );
}
