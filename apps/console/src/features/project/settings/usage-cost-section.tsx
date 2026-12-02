import { useQuery } from "@tanstack/react-query";
import { SettingsGroup, SettingsRow, Section, Switch } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { projectUsageCostQuery } from "~/api/queries/project-settings";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";

export function UsageCostSection({ org, project, canChange, archived }: { org: string; project: string; canChange: boolean; archived: boolean }) {
  const needs = useNeedsRight(org, project);
  const query = projectUsageCostQuery(org, project);
  const settings = useQuery(query);
  const save = useApiMutation({
    mutationFn: async (enabled: boolean) =>
      data(await api.PATCH("/platform/v1/orgs/{org}/projects/{project}/usage-cost", { params: { path: { org, project } }, body: { enabled } })),
    invalidates: [query.queryKey],
    onSuccess: (s) =>
      toast.success(s.enabled ? t("project.usageCost.on", "Cost in replies turned on") : t("project.usageCost.off", "Cost in replies turned off")),
  });
  const s = settings.data;
  const locked = !canChange ? needs("project.update") : archived ? t("project.settings.archivedReadOnly", "An archived project can't change") : undefined;
  return (
    <Section
      spacing="settings"
      title={t("project.usageCost.title", "Cost in replies")}
      description={t("project.usageCost.hint", "Coding tools and SDKs read what a request cost from its reply.")}
    >
      <SettingsGroup>
        <SettingsRow
          title={t("project.usageCost.use", "Put the cost in the usage object")}
          description={
            !s
              ? undefined
              : s.enabled
                ? t("project.usageCost.onHint", "Keys whose owner may view costs get usage.cost.")
                : t("project.usageCost.offHint", "Replies hold only what the provider's API defines.")
          }
          control={
            <Switch
              aria-label={t("project.usageCost.use", "Put the cost in the usage object")}
              checked={!!s?.enabled}
              disabled={!s || !!locked}
              {...(locked ? { disabledReason: locked } : {})}
              loading={save.isPending}
              onCheckedChange={(on) => save.mutate(on)}
            />
          }
        />
      </SettingsGroup>
    </Section>
  );
}
