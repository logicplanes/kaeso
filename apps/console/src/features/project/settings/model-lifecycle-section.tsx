import { useQuery } from "@tanstack/react-query";
import { Section, SettingsGroup, SettingsRow } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { ModelLifecycleSettings } from "~/api/generated/types";
import { modelLifecycleQuery } from "~/api/queries/project-settings";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";
import { SavedSwitch } from "~/kaeso/saved-switch";

export function ModelLifecycleSection({ org, project, canChange, archived }: { org: string; project: string; canChange: boolean; archived: boolean }) {
  const needs = useNeedsRight(org, project);
  const query = modelLifecycleQuery(org, project);
  const settings = useQuery(query);
  const save = useApiMutation({
    mutationFn: async (body: ModelLifecycleSettings) =>
      data(await api.PUT("/platform/v1/orgs/{org}/projects/{project}/model-lifecycle", { params: { path: { org, project } }, body })),
    answers: query,
    invalidates: [query.queryKey],
    onSuccess: () => toast.success(t("project.lifecycle.saved", "Model retirement settings saved")),
  });
  const s = settings.data;
  const locked = !canChange ? needs("models.manage") : archived ? t("project.settings.archivedReadOnly", "An archived project can't change") : undefined;
  const row = (key: keyof ModelLifecycleSettings, title: string, description: string) => (
    <SettingsRow
      title={title}
      description={description}
      control={
        <SavedSwitch
          aria-label={title}
          checked={!!s?.[key]}
          disabled={!s || !!locked}
          {...(locked ? { disabledReason: locked } : {})}
          save={(v) => (s ? save.mutateAsync({ ...s, ...(save.isPending ? save.variables : {}), [key]: v }) : undefined)}
        />
      }
    />
  );
  return (
    <Section spacing="settings" title={t("project.lifecycle.title", "Model retirement")}>
      <SettingsGroup>
        {row(
          "move_on_shutdown",
          t("project.lifecycle.move", "Move aliases on shutdown"),
          t("project.lifecycle.moveHint", "They move to the replacement; off, they keep the model."),
        )}
        {row(
          "serve_replacement",
          t("project.lifecycle.serve", "Answer retired models with the replacement"),
          t("project.lifecycle.serveHint", "Off, requests to a retired model fail with 410."),
        )}
      </SettingsGroup>
    </Section>
  );
}
