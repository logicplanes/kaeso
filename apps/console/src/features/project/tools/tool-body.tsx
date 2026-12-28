import { Banner, Button, KeyValue, Section } from "@logicplanes/kaeso-ui";
import { formatDate, formatNumber } from "@logicplanes/kaeso-ui/format";
import type { ProjectToolView } from "~/api/generated/types";
import { useNeedsRight } from "~/auth/needs-right";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { SavedSwitch } from "~/kaeso/saved-switch";
import { ToolDefinition } from "~/kaeso/tool-definition";
import { ToolLead } from "~/kaeso/tool-facts";
import { useToolSwitches } from "./use-tool-switches";

export function ToolBody({ org, project, tool }: { org: string; project: string; tool: ProjectToolView; onClose: () => void }) {
  const orgRights = useOrgRights(org);
  const canManage = useProjectRights(org, project).has("tools.manage");
  const needs = useNeedsRight(org, project);
  const switches = useToolSwitches(org, project);
  const held = tool.state === "changed";
  return (
    <div className="flex flex-col gap-32">
      {held && (
        <Banner
          tone="warning"
          title={t("project.tools.changedTitle", "{server} changed this tool", { server: tool.server_name })}
          {...(orgRights.has("mcp_servers.view")
            ? {
                actions: (
                  <Button size="sm" href={`/orgs/${org}/mcp-servers?server=${tool.server}`}>
                    {t("project.tools.review", "Review the change")}
                  </Button>
                ),
              }
            : {})}
        >
          {t("project.tools.changedHint", "The portal offers it again once an admin approves the change.")}
        </Banner>
      )}
      <div className="flex flex-col gap-20">
        <ToolLead tool={tool} />
        <SavedSwitch
          label={
            held && tool.enabled
              ? t("project.tools.offeredOnceApproved", "Offered again once the change is approved")
              : t("project.tools.offered", "Offered in this project")
          }
          description={
            tool.offered
              ? t("project.tools.whoHint", "For people and keys with Use tools whose tool access includes it.")
              : t("project.tools.notOffered", "Nobody can call it now.")
          }
          checked={tool.enabled}
          disabled={!canManage || tool.state !== "active"}
          {...(!canManage
            ? { disabledReason: needs("tools.manage") }
            : tool.state !== "active"
              ? { disabledReason: t("project.tools.waitsForReview", "Waits for review") }
              : {})}
          save={(enabled) => switches.mutateAsync({ tools: [tool], enabled })}
        />
      </div>
      <ToolDefinition tool={tool}>
        {tool.calls_7d != null && (
          <Section
            title={t("project.tools.use", "Use")}
            spacing="none"
            actions={
              <Button size="sm" variant="ghost" href={`/orgs/${org}/projects/${project}/logs?kind=tools&call_tool=${encodeURIComponent(tool.exposed_name)}`}>
                {t("project.tools.seeCalls", "See its calls")}
              </Button>
            }
          >
            <KeyValue
              items={[
                { label: t("project.tools.calls7d", "Calls in 7 days"), value: formatNumber(tool.calls_7d) },
                {
                  label: t("project.tools.lastCall", "Last call"),
                  value: tool.last_call_at ? formatDate(tool.last_call_at, { time: true }) : t("common.never", "Never"),
                },
              ]}
            />
          </Section>
        )}
      </ToolDefinition>
    </div>
  );
}
