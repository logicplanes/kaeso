import { useQuery } from "@tanstack/react-query";
import { SettingsGroup, SettingsRow, Section } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { agentCatalogueQuery, instanceAgentPolicyQuery } from "~/api/queries/agents";
import { useApiMutation } from "~/auth/mutation";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";
import { SavedSelect } from "~/kaeso/saved-select";
import { SavedSwitch } from "~/kaeso/saved-switch";

export function AgentsSettings() {
  const policy = useQuery(instanceAgentPolicyQuery);
  const cat = useQuery(agentCatalogueQuery);
  const save = useApiMutation({
    mutationFn: async (next: { allowed: boolean; max: string }) => data(await api.PUT("/platform/v1/instance/settings/agents", { body: next })),
    answers: instanceAgentPolicyQuery,
    invalidates: [["instance", "agent-policy"]],
    onSuccess: () => toast.success(t("instance.agents.saved", "Agent policy saved")),
  });
  const p = policy.data;
  if (!p) return null;
  return (
    <Section spacing="settings" title={t("instance.agents.title", "Agents")}>
      <SettingsGroup>
        <SettingsRow
          title={t("instance.agents.allow", "Allow agents")}
          description={t("instance.agents.allowHint", "Off signs every agent out at its next call.")}
          control={
            <SavedSwitch
              aria-label={t("instance.agents.allow", "Allow agents")}
              checked={p.allowed}
              save={(allowed) => save.mutateAsync({ allowed, max: p.max })}
            />
          }
        />
        {p.allowed && cat.data && (
          <SettingsRow
            title={t("instance.agents.max", "Most on the instance")}
            description={t("instance.agents.maxHint", "Applies to every agent, within its user's own rights.")}
            control={
              <div className="w-full sm:w-240">
                <SavedSelect
                  aria-label={t("instance.agents.max", "Most on the instance")}
                  size="sm"
                  fullWidth
                  options={cat.data.instance_presets.map((x) => ({ value: x.id, label: x.name, description: x.description }))}
                  value={p.max}
                  waits={save.isPending}
                  save={(max) => save.mutateAsync({ allowed: p.allowed, max })}
                />
              </div>
            }
          />
        )}
      </SettingsGroup>
    </Section>
  );
}
