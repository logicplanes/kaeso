import { SettingsRow } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { projectListKey, projectViewKey } from "~/api/queries/projects";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { t } from "~/i18n";
import { HintAndReason } from "~/kaeso/setting-controls";
import { toast } from "~/shell/toast";
import { SavedSelect } from "~/kaeso/saved-select";

/** How many times a step tries its model again, as people read it: never, once, twice or 3 times. */
export const retriesLabel = (count: number): string =>
  t("project.retries.count", "{count, plural, =0 {Never} one {Once} =2 {Twice} other {# times}}", { count });

export function RetriesRow({
  org,
  project,
  retries,
  canChange,
  archived,
}: {
  org: string;
  project: string;
  retries: number;
  canChange: boolean;
  archived: boolean;
}) {
  const save = useApiMutation({
    mutationFn: async (next: number) =>
      data(await api.PATCH("/platform/v1/orgs/{org}/projects/{project}", { params: { path: { org, project } }, body: { retries: next } })),
    invalidates: [projectListKey(org), projectViewKey(org, project), ["orgs", org, "projects", project, "models"]],
    onSuccess: (p) => toast.success(t("project.retries.saved", "Tries again: {times}", { times: retriesLabel(p.retries).toLowerCase() })),
  });
  const needs = useNeedsRight(org, project);
  const locked = !canChange ? needs("project.update") : archived ? t("project.settings.archivedReadOnly", "An archived project can't change") : undefined;
  return (
    <SettingsRow
      title={t("project.retries.title", "Retries")}
      description={<HintAndReason hint={t("project.retries.tryAgainHint", "After a dropped connection, a 5xx or an overload.")} reason={locked} />}
      control={
        <div className="sm:w-160">
          <SavedSelect
            aria-label={t("project.retries.title", "Retries")}
            size="sm"
            fullWidth
            value={String(retries)}
            disabled={!!locked}
            save={(v) => save.mutateAsync(Number(v))}
            options={[0, 1, 2, 3].map((n) => ({ value: String(n), label: retriesLabel(n) }))}
          />
        </div>
      }
    />
  );
}
