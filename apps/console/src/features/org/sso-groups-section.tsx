import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Button, Field, Input, RolePicker, Section, Segmented, Select, SettingsGroup, SettingsRow, Text, icons } from "@logicplanes/kaeso-ui";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import { isApiError } from "~/api/errors";
import type { GroupRule, GroupRuleProject, SsoGroups as SsoGroupsView } from "~/api/generated/types";
import { orgProjectsQuery } from "~/api/queries/projects";
import { useOrgGiver } from "~/auth/givers";
import { useApiMutation } from "~/auth/mutation";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { useCatalogue } from "~/kaeso/catalogue";
import { roleOptions, rolesOfScope, useRoles } from "~/kaeso/roles";
import { CodeText } from "~/kaeso/code-text";
import { refusal } from "~/kaeso/setting-controls";
import { useUnsaved } from "~/kaeso/unsaved";
import { toast } from "~/shell/toast";

const NO_ROLE = "none";

type GroupsDraft = { claim: string; scopes: string; mode: SsoGroupsView["mode"]; rules: Rule[] };

type Rule = GroupRule & { projects: GroupRuleProject[] };

/** What is saved, the same for what the page holds and what the server sent. */
const settingsOf = (claim: string, scopes: string[], mode: SsoGroupsView["mode"], rules: SsoGroupsView["rules"]) => ({
  claim: claim.trim(),
  scopes,
  mode,
  rules: rules.map(({ group, role, projects }) => ({
    group: group.trim(),
    role: role ?? null,
    projects: (projects ?? []).map((p) => ({ project: p.project, role: p.role })),
  })),
});

type Settings = ReturnType<typeof settingsOf>;

const settingsOfDraft = ({ claim, scopes, mode, rules }: GroupsDraft): Settings => settingsOf(claim, scopes.split(/\s+/).filter(Boolean), mode, rules);

const groupsQuery = (org: string) => ({
  queryKey: ["orgs", org, "security", "sso", "groups"] as const,
  queryFn: async (): Promise<SsoGroupsView> => data(await api.GET("/platform/v1/orgs/{org}/security/sso/groups", { params: { path: { org } } })),
});

/** Security › Single sign-on › Groups: roles and projects from the identity provider's groups. */
export function SsoGroups({ org }: { org: string }) {
  const groups = useQuery(groupsQuery(org));
  return groups.data ? <GroupsEditor org={org} initial={groups.data} /> : null;
}

function GroupsEditor({ org, initial }: { org: string; initial: SsoGroupsView }) {
  const canManage = useOrgRights(org).has("security.sso.manage");
  const stored = settingsOf(initial.claim, initial.scopes, initial.mode, initial.rules);
  // Null until something is edited, so a page nobody touched follows the server.
  const [draft, setDraft] = useState<GroupsDraft | null>(null);
  const { claim, scopes, mode, rules } = draft ?? { ...stored, scopes: stored.scopes.join(" ") };
  const change = (part: Partial<GroupsDraft>) => setDraft({ claim, scopes, mode, rules, ...part });
  const setRules = (next: Rule[]) => change({ rules: next });
  const roles = useRoles(org);
  const cat = useCatalogue(org);
  const giver = useOrgGiver(org);
  // A role in a project comes from here only with rights its giver holds in every project, whichever it is.
  const inProjects = { held: giver.everyProject ?? new Set<string>(), isOwner: giver.isOwner };
  const orgRoles = rolesOfScope(roles, "org").filter((r) => r.id !== "owner");
  const projectRoles = rolesOfScope(roles, "project");
  const projects = useQuery(orgProjectsQuery(org)).data ?? [];
  const settings = settingsOfDraft({ claim, scopes, mode, rules });
  const changed = JSON.stringify(settings) !== JSON.stringify(stored);
  const queryClient = useQueryClient();
  const save = useApiMutation({
    mutationFn: async (body: Settings) =>
      data(
        await api.PUT("/platform/v1/orgs/{org}/security/sso/groups", {
          params: { path: { org } },
          body,
        }),
      ),
    invalidates: [groupsQuery(org).queryKey],
    onSuccess: (saved, sent) => {
      queryClient.setQueryData(groupsQuery(org).queryKey, saved);
      // What was typed while it was saved stays, to be saved next.
      setDraft((now) => (now && JSON.stringify(settingsOfDraft(now)) !== JSON.stringify(sent) ? now : null));
      toast.success(t("org.ssoGroups.saved", "Group rules saved"));
    },
  });
  const refused = JSON.stringify(save.variables) === JSON.stringify(settings) ? refusal(save.error) : undefined;
  const field = refused && isApiError(save.error) ? save.error.param : undefined;
  const why = refused ? <CodeText text={refused} /> : undefined;
  const unsaved = useUnsaved(changed);
  const edit = (i: number, rule: Rule) => setRules(rules.map((r, j) => (j === i ? rule : r)));
  const editProject = (i: number, rule: Rule, k: number, change: Partial<GroupRuleProject>) =>
    edit(i, { ...rule, projects: rule.projects.map((q, m) => (m === k ? { ...q, ...change } : q)) });
  const firstProject = projects.at(0);
  return (
    <Section
      spacing="settings"
      title={t("org.ssoGroups.title", "Groups")}
      description={t("org.ssoGroups.hint", "Rules give roles and projects from the provider's groups at each sign-in.")}
    >
      <SettingsGroup>
        <SettingsRow
          title={t("org.ssoGroups.claim", "Groups claim")}
          control={
            <div className="sm:w-240">
              <Field error={field === "claim" ? why : undefined}>
                <Input
                  size="sm"
                  aria-label={t("org.ssoGroups.claim", "Groups claim")}
                  disabled={!canManage}
                  value={claim}
                  onChange={(e) => change({ claim: e.target.value })}
                />
              </Field>
            </div>
          }
        />
        <SettingsRow
          title={t("org.ssoGroups.scopes", "Extra scopes")}
          control={
            <div className="sm:w-240">
              <Field error={field === "scopes" ? why : undefined}>
                <Input
                  size="sm"
                  aria-label={t("org.ssoGroups.scopes", "Extra scopes")}
                  disabled={!canManage}
                  value={scopes}
                  onChange={(e) => change({ scopes: e.target.value })}
                />
              </Field>
            </div>
          }
        />
        <SettingsRow
          title={t("org.ssoGroups.mode", "Mode")}
          description={
            mode === "sync"
              ? t("org.ssoGroups.syncHint", "Takes away what a rule gave once no rule gives it.")
              : t("org.ssoGroups.addHint", "Never takes anything away.")
          }
          control={
            <Segmented
              aria-label={t("org.ssoGroups.mode", "Mode")}
              size="sm"
              disabled={!canManage}
              value={mode}
              onValueChange={(v) => change({ mode: v })}
              options={[
                { value: "add", label: t("org.ssoGroups.addOnly", "Add only") },
                { value: "sync", label: t("org.ssoGroups.sync", "Keep in sync") },
              ]}
            />
          }
        />
        <SettingsRow
          title={t("org.ssoGroups.yours", "Groups in your last sign-in")}
          description={initial.your_last_groups?.join(", ") || t("org.ssoGroups.yoursNone", "None yet; sign in through the provider to see yours.")}
        />
        {initial.claim_missing_at && (
          <SettingsRow
            title={t("org.ssoGroups.missing", "Claim missing")}
            description={t("org.ssoGroups.missingHint", "A sign-in {when} lacked the claim; nothing changed.", {
              when: formatRelative(initial.claim_missing_at),
            })}
          />
        )}
      </SettingsGroup>
      <div className="mt-16 flex flex-col gap-16">
        {rules.map((rule, i) => (
          <SettingsGroup key={i} aria-label={t("org.ssoGroups.ruleN", "Rule {n}", { n: i + 1 })}>
            <SettingsRow
              title={t("org.ssoGroups.ruleN", "Rule {n}", { n: i + 1 })}
              control={
                <div className="flex w-full min-w-0 items-center gap-8">
                  <div className="min-w-0 flex-1 sm:w-200 sm:flex-none">
                    <Input
                      aria-label={t("org.ssoGroups.group", "Group of rule {n}", { n: i + 1 })}
                      size="sm"
                      disabled={!canManage}
                      value={rule.group}
                      placeholder={t("org.ssoGroups.groupExample", "kaeso-admins")}
                      onChange={(e) => edit(i, { ...rule, group: e.target.value })}
                    />
                  </div>
                  <RolePicker
                    appearance="select"
                    aria-label={t("org.ssoGroups.role", "Role of rule {n}", { n: i + 1 })}
                    size="sm"
                    disabled={!canManage}
                    value={rule.role ?? NO_ROLE}
                    onValueChange={(v) => edit(i, { ...rule, role: v === NO_ROLE ? null : v })}
                    roles={[{ value: NO_ROLE, label: t("org.ssoGroups.noRole", "No organization role"), apart: true }, ...roleOptions(cat, orgRoles, giver)]}
                  />
                  {canManage && (
                    <Button
                      size="sm"
                      variant="quiet"
                      icon={icons.delete}
                      aria-label={t("org.ssoGroups.removeRule", "Remove rule")}
                      onClick={() => setRules(rules.filter((_, j) => j !== i))}
                    />
                  )}
                </div>
              }
            />
            {rule.projects.map((p, k) => (
              <SettingsRow
                key={k}
                title={common.project()}
                control={
                  <div className="flex w-full min-w-0 items-center gap-8">
                    <div className="min-w-0 flex-1 sm:flex-none">
                      <Select
                        aria-label={t("org.ssoGroups.project", "Project {k} of rule {n}", { k: k + 1, n: i + 1 })}
                        size="sm"
                        fullWidth
                        disabled={!canManage}
                        value={p.project}
                        onValueChange={(v) => editProject(i, rule, k, { project: v })}
                        options={projects.map((x) => ({ value: x.id, label: x.name }))}
                      />
                    </div>
                    <div className="min-w-0 flex-1 sm:flex-none">
                      <RolePicker
                        appearance="select"
                        aria-label={t("org.ssoGroups.projectRole", "Role in project {k} of rule {n}", { k: k + 1, n: i + 1 })}
                        size="sm"
                        fullWidth
                        disabled={!canManage}
                        value={p.role}
                        onValueChange={(v) => editProject(i, rule, k, { role: v })}
                        roles={roleOptions(cat, projectRoles, inProjects)}
                      />
                    </div>
                    {canManage && (
                      <Button
                        size="sm"
                        variant="quiet"
                        icon={icons.delete}
                        aria-label={t("org.ssoGroups.removeProject", "Remove project")}
                        onClick={() => edit(i, { ...rule, projects: rule.projects.filter((_, m) => m !== k) })}
                      />
                    )}
                  </div>
                }
              />
            ))}
            {canManage && (
              <SettingsRow
                title={
                  <Text tone="secondary" weight="regular">
                    {t("org.ssoGroups.projectsHint", "A rule can also give roles in projects.")}
                  </Text>
                }
                control={
                  <Button
                    size="sm"
                    disabled={!firstProject}
                    onClick={() => firstProject && edit(i, { ...rule, projects: [...rule.projects, { project: firstProject.id, role: "developer" }] })}
                  >
                    {t("org.ssoGroups.addProject", "Add project")}
                  </Button>
                }
              />
            )}
          </SettingsGroup>
        ))}
        {refused && field !== "claim" && field !== "scopes" && (
          <Text variant="small" tone="danger" role="alert">
            {why}
          </Text>
        )}
        {canManage && (
          <div className="flex gap-8">
            <Button size="sm" onClick={() => setRules([...rules, { group: "", role: null, projects: [] }])}>
              {t("org.ssoGroups.addRule", "Add rule")}
            </Button>
            {changed && (
              <Button size="sm" variant="primary" loading={save.isPending} onClick={() => save.mutate(settings)}>
                {t("org.ssoGroups.save", "Save group rules")}
              </Button>
            )}
          </div>
        )}
      </div>
      {unsaved.confirm}
    </Section>
  );
}
