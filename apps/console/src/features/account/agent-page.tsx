import { useState } from "react";
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AlertDialog, Banner, Button, Empty, GrantSummary, Input, List, Section, SettingsGroup, SettingsRow, Text, icons } from "@logicplanes/kaeso-ui";
import { formatDate, formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import { isApiError } from "~/api/errors";
import type { AgentActivityView, AgentCatalogue, AgentView, Grantable } from "~/api/generated/types";
import { agentActivityQuery, agentCatalogueQuery, agentQuery, grantableQuery } from "~/api/queries/agents";
import { useApiMutation } from "~/auth/mutation";
import { useSession } from "~/auth/session";
import { LoadFailed } from "~/features/org/load-failed";
import { modelLabel } from "~/format/agent";
import { t } from "~/i18n";
import { leaveUnsaved, useUnsaved } from "~/kaeso/unsaved";
import { AgentGrantEditor, PresetPicker } from "~/kaeso/agent-grant-editor";
import { fromGrant, gainedSensitive, rightLabels, summaryLines, toGrant, withRequested, type AgentDraft } from "~/kaeso/agent-grant";
import { SavedField, refusal, useDraft } from "~/kaeso/setting-controls";
import { SettingsLoading, SettingsPage } from "~/shell/settings-page";
import { toast } from "~/shell/toast";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";
import { withUnseen } from "~/kaeso/unseen";

export interface AgentSearch {
  add?: string;
  org?: string;
  project?: string;
}

const AGENTS = [["me", "agents"]];

export function AgentPage({ agent, search }: { agent: string; search: AgentSearch }) {
  const view = useQuery(agentQuery(agent));
  const cat = useQuery(agentCatalogueQuery);
  const grantable = useQuery(grantableQuery);
  if (view.isError) {
    const gone = isApiError(view.error) && view.error.type === "not_found";
    return (
      <SettingsPage title={t("account.agent", "Agent")} context={t("account.agents", "Agents")}>
        {gone ? (
          <Empty
            icon={icons.agent}
            title={t("account.agentGone", "This agent was revoked or doesn't exist.")}
            actions={
              <Button size="sm" href="/settings/account/agents">
                {t("account.backToAgents", "Back to agents")}
              </Button>
            }
          />
        ) : (
          <LoadFailed query={view} title={t("account.agentFailed", "This agent couldn't load")} />
        )}
      </SettingsPage>
    );
  }
  if (!view.data || !cat.data || !grantable.data) {
    return (
      <SettingsPage title={view.data?.name ?? t("account.agent", "Agent")} context={t("account.agents", "Agents")}>
        <SettingsLoading
          sections={[
            { title: t("account.agentDetails", "Details"), rows: 1, lines: 1 },
            { title: t("account.agentRights", "Rights"), rows: 4 },
          ]}
        />
      </SettingsPage>
    );
  }
  return <Loaded key={view.data.id} agent={view.data} cat={cat.data} grantable={grantable.data} search={search} />;
}

function Loaded({ agent, cat, grantable, search }: { agent: AgentView; cat: AgentCatalogue; grantable: Grantable; search: AgentSearch }) {
  const navigate = useNavigate();
  const model = modelLabel(agent.model);
  const saved = fromGrant(agent.grant, grantable);
  const askedFor = rightLabels(cat, [search.add ?? ""]);
  const [requested] = useState(() => (search.add ? withRequested(cat, grantable, saved, search.add, search.org, search.project) : null));
  const [draft, setDraft] = useState<AgentDraft>(requested?.draft ?? saved);
  const draftName = useDraft(agent.name);
  const name = draftName.value;
  const [confirming, setConfirming] = useState<string[] | null>(null);
  const [revoking, setRevoking] = useState(false);
  const [customizing, setCustomizing] = useState(() => !!requested);

  const details = useApiMutation({
    mutationFn: async (next: string) =>
      data(
        await api.PATCH("/platform/v1/me/agents/{agent}", {
          params: { path: { agent: agent.id } },
          body: { name: next },
        }),
      ),
    invalidates: AGENTS,
    onSuccess: () => toast(t("account.agentSaved", "Agent saved")),
  });
  const rights = useApiMutation({
    mutationFn: async (d: AgentDraft) =>
      data(await api.PUT("/platform/v1/me/agents/{agent}/rights", { params: { path: { agent: agent.id } }, body: toGrant(d) })),
    invalidates: AGENTS,
    onSuccess: () => {
      toast(t("account.agentRightsSaved", "Rights saved"));
      if (search.add) void navigate({ to: "/settings/account/agents/$agent", params: { agent: agent.id }, search: {}, replace: true });
    },
  });
  const revoke = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/me/agents/{agent}", { params: { path: { agent: agent.id } } });
    },
    invalidates: AGENTS,
    onSuccess: async () => {
      toast(t("account.agentRevoked", "Agent revoked"));
      await leaveUnsaved(() => navigate({ to: "/settings/account/agents" }));
    },
  });

  const changedRights = JSON.stringify(toGrant(draft)) !== JSON.stringify(toGrant(saved));
  const stored = rights.isSuccess && JSON.stringify(toGrant(rights.variables)) === JSON.stringify(toGrant(draft));
  // A right the address asked for is filled in, not entered.
  const entered = JSON.stringify(toGrant(draft)) !== JSON.stringify(toGrant(requested?.draft ?? saved));
  const renamed = name.trim() !== agent.name && details.data?.name !== name.trim();
  const unsaved = useUnsaved((changedRights && entered && !stored) || renamed);
  const unchanged = changedRights ? {} : { disabledReason: t("account.noChange", "No change to save") };
  const saveRights = () => {
    const sensitive = gainedSensitive(cat, saved, draft);
    if (sensitive.length) setConfirming(sensitive);
    else void rights.mutateAsync(draft);
  };

  return (
    <SettingsPage title={agent.name} context={t("account.agents", "Agents")}>
      {unsaved.confirm}
      <Section spacing="settings" title={t("account.agentDetails", "Details")}>
        {requested && (
          <Banner
            className="mb-12"
            tone={requested.held ? "info" : "warning"}
            title={
              requested.held
                ? t("account.agentAsks", "The agent asks for {right}", { right: askedFor })
                : t("account.agentAsksNotHeld", "The agent asks for {right}, which you don't hold", { right: askedFor })
            }
          >
            {requested.held
              ? t("account.agentAsksHint", "It's added below; save the rights to give it.")
              : t("account.agentAsksNotHeldHint", "Ask an admin for it first; an agent never gets more than you hold.")}
          </Banner>
        )}
        <SettingsGroup>
          <SettingsRow
            title={t("common.name", "Name")}
            control={
              <SavedField
                error={details.variables === name.trim() ? refusal(details.error) : undefined}
                changed={draftName.changed}
                reason={name.trim() ? undefined : t("account.enterName", "Enter a name")}
                saving={details.isPending}
                onSave={() => {
                  draftName.edit(name.trim());
                  if (name.trim() !== agent.name) details.mutate(name.trim());
                }}
                onReset={draftName.reset}
              >
                <Input aria-label={t("common.name", "Name")} size="sm" value={name} onChange={(e) => draftName.edit(e.target.value)} maxLength={100} />
              </SavedField>
            }
          />
          {agent.client && agent.client !== agent.name && <SettingsRow title={t("account.agentApp", "App")} value={withUnseen(agent.client)} />}
          {model && <SettingsRow title={t("account.agentModelFamily", "Model family")} value={model} />}
          <SettingsRow title={t("account.agentAdded", "Added")} value={formatDate(agent.created_at)} />
          <SettingsRow title={t("common.lastUsed", "Last used")} value={agent.last_used_at ? formatRelative(agent.last_used_at) : t("common.never", "Never")} />
          <SettingsRow
            title={t("account.revokeAgentTitle", "Revoke access")}
            description={t("account.revokeAgentHint", "It's signed out at once and can't act for you any more.")}
            control={
              <Button size="sm" variant="danger-secondary" onClick={() => setRevoking(true)}>
                {t("account.revokeAgent", "Revoke")}
              </Button>
            }
          />
        </SettingsGroup>
      </Section>
      <Section spacing="settings" title={t("account.agentRights", "Rights")}>
        <div className="flex flex-col gap-16">
          <PresetPicker cat={cat} grantable={grantable} value={draft} onChange={setDraft} />
          <GrantSummary
            aria-label={t("public.agentCan", "What it can do")}
            items={summaryLines(cat, grantable, draft)}
            action={
              <Button size="sm" variant="secondary" onClick={() => setCustomizing(true)}>
                {t("kaeso.rights.customize", "Customize")}
              </Button>
            }
          />
          <AgentGrantEditor
            cat={cat}
            grantable={grantable}
            value={draft}
            onChange={setDraft}
            open={customizing}
            onOpenChange={setCustomizing}
            title={t("kaeso.agents.customizeTitle", "Customize {name}", { name: agent.name })}
            description={t("account.customizeAgentHint", "Nothing changes until you save the rights.")}
            {...(requested ? { start: "organizations" as const } : {})}
          />
          <div className="flex gap-8">
            <Button variant="primary" size="sm" loading={rights.isPending} disabled={!changedRights} {...unchanged} onClick={saveRights}>
              {t("account.saveAgentRights", "Save rights")}
            </Button>
            <Button
              size="sm"
              disabled={!changedRights || rights.isPending}
              {...(changedRights ? {} : { disabledReason: t("account.nothingToDiscard", "No change to discard") })}
              onClick={() => setDraft(saved)}
            >
              {t("common.discard", "Discard")}
            </Button>
          </div>
        </div>
      </Section>
      <Activity agent={agent.id} grantable={grantable} />
      <AlertDialog
        open={confirming !== null}
        onOpenChange={(o) => !o && setConfirming(null)}
        tone="danger"
        title={t("public.confirmAgentRights", "Give this agent sensitive rights?")}
        description={t("public.confirmAgentRightsList", "It would get {rights}; you may need to sign in again first.", {
          rights: rightLabels(cat, confirming ?? []),
        })}
        confirmLabel={t("account.saveAgentRights", "Save rights")}
        onConfirm={() => {
          setConfirming(null);
          return rights.mutateAsync(draft);
        }}
      />
      <AlertDialog
        open={revoking}
        onOpenChange={setRevoking}
        tone="danger"
        title={t("account.revokeAgentConfirm", "Revoke access?")}
        description={tRich("account.revokeAgentConfirmHint", "{name} is signed out at once and can't act for you until you connect it again.", {
          name: <Named>{agent.name}</Named>,
        })}
        confirmLabel={t("account.revokeAgent", "Revoke")}
        loading={revoke.isPending}
        onConfirm={() => revoke.mutateAsync()}
      />
    </SettingsPage>
  );
}

const RESULTS: Readonly<Record<string, () => string>> = {
  ok: () => t("account.agentCallOk", "Done"),
  insufficient_rights: () => t("account.agentCallNoRight", "Missing a right"),
};

function Activity({ agent, grantable }: { agent: string; grantable: Grantable }) {
  const activity = useInfiniteQuery(agentActivityQuery(agent));
  const session = useSession();
  const calls = activity.data?.pages.flatMap((p) => p.data) ?? [];
  // Where a call acted, by the names the user could open to an agent; an organization they can't any more falls back
  // to their memberships, then to its id. Account and instance tools act nowhere in particular.
  const place = (c: AgentActivityView): string | undefined => {
    if (!c.org_id) return undefined;
    const org = grantable.orgs.find((o) => o.id === c.org_id);
    const orgName = org?.name ?? session.memberships.find((m) => m.org_id === c.org_id)?.org_name ?? c.org_id;
    if (!c.project_id) return orgName;
    const project = org?.projects.find((p) => p.id === c.project_id)?.name ?? c.project_id;
    return t("account.agentCallPlace", "{org} › {project}", { org: orgName, project });
  };
  return (
    <Section
      spacing="settings"
      title={t("account.agentActivity", "Activity")}
      description={t("account.agentActivityHint", "This list shows MCP tool calls from the last 90 days and excludes CLI commands.")}
    >
      {activity.isError ? (
        <LoadFailed size="compact" query={activity} title={t("account.agentActivityFailed", "The activity couldn't load")} />
      ) : activity.isSuccess && calls.length === 0 ? (
        <Empty size="card" icon={icons.tools} title={t("account.agentNoActivity", "No tool calls yet")} />
      ) : (
        <List
          density="comfortable"
          wrapSubtitle
          aria-label={t("account.agentActivity", "Activity")}
          loading={activity.isPending}
          ghost={activity.isPending && { date: false }}
          items={calls.map((c) => {
            const where = place(c);
            return {
              id: c.id,
              textValue: c.tool,
              title: (
                <span className="flex min-w-0 flex-wrap items-center gap-x-8 gap-y-2">
                  <Text mono className="wrap-anywhere">
                    {c.tool}
                  </Text>
                  {where && (
                    <Text variant="small" tone="secondary" truncate>
                      {where}
                    </Text>
                  )}
                </span>
              ),
              subtitle: t("account.agentCall", "{result} · {when} · {address}", {
                result: RESULTS[c.result]?.() ?? c.result,
                when: formatRelative(c.at),
                address: c.ip ?? t("account.unknownAddress", "Unknown address"),
              }),
              meta: c.target && (
                <Text variant="small" tone="secondary" truncate>
                  {c.target}
                </Text>
              ),
            };
          })}
          hasMore={activity.hasNextPage}
          loadingMore={activity.isFetchingNextPage}
          onLoadMore={() => void activity.fetchNextPage()}
        />
      )}
    </Section>
  );
}
