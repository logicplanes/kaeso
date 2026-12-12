import { agentModel, modelName } from "@logicplanes/kaeso-ui";
import { formatDate, formatRelative } from "@logicplanes/kaeso-ui/format";
import type { AgentView } from "~/api/generated/types";
import { t } from "~/i18n";

export const modelLabel = (model: string): string | undefined => (agentModel(model) === "unknown" ? undefined : modelName(model));

export function agentDates(a: Pick<AgentView, "created_at" | "last_used_at">): string {
  return t("account.agentAddedUsed", "Added {created} · used {used}", {
    created: formatDate(a.created_at),
    used: a.last_used_at ? formatRelative(a.last_used_at) : t("account.agentNeverUsed", "never"),
  });
}

export function agentLabel(agent: Pick<AgentView, "model" | "client" | "name">): string | undefined {
  return modelLabel(agent.model) ?? (agent.client && agent.client !== agent.name ? agent.client : undefined);
}
