import { useCallback, useLayoutEffect, useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AlertDialog,
  Avatar,
  Badge,
  Button,
  Combobox,
  DialogScope,
  Empty,
  Input,
  KeyValue,
  List,
  RolePicker,
  Section,
  Select,
  Skeleton,
  Text,
  icons,
} from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { ModelPicker } from "@logicplanes/kaeso-ui/playground";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import { isApiError } from "~/api/errors";
import type { GroupDetail, GroupProject, GroupRule } from "~/api/generated/types";
import { groupQuery, groupsKey } from "~/api/queries/groups";
import { orgMembersQuery } from "~/api/queries/orgs";
import { catalogueQuery } from "~/api/queries/models";
import { orgProjectsQuery } from "~/api/queries/projects";
import { useOrgGiver } from "~/auth/givers";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { useOrgRights } from "~/auth/session";
import { compareNames } from "~/format/collate";
import { t } from "~/i18n";
import { leaveUnsaved, useUnsaved } from "~/kaeso/unsaved";
import { common } from "~/i18n/common";
import { catalogueModelOption, keepChosen } from "~/kaeso/model-options";
import { useOrgPrices } from "~/kaeso/org-prices";
import { useModelPickerProviders } from "~/kaeso/providers";
import { useCatalogue } from "~/kaeso/catalogue";
import { roleOptions, rolesOfScope, useRoles } from "~/kaeso/roles";
import { toast } from "~/shell/toast";
import { groupMembersLabel, groupSourceLabel } from "./groups-panel";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";

const invalidations = (org: string) => [groupsKey(org)];

export function GroupBody({ org, groupId, onClose }: { org: string; groupId: string; onClose: () => void }) {
  const navigate = useNavigate();
  const rights = useOrgRights(org);
  const needs = useNeedsRight(org);
  const group = useQuery(groupQuery(org, groupId));
  const [deleting, setDeleting] = useState(false);
  const [edited, setEdited] = useState({ details: false, grants: false });
  const unsaved = useUnsaved(edited.details || edited.grants, "group");
  const onDetails = useCallback((details: boolean) => setEdited((e) => ({ ...e, details })), []);
  const onGrants = useCallback((grants: boolean) => setEdited((e) => ({ ...e, grants })), []);

  if (group.isPending) return <Skeleton announce shape="fields" />;
  if (group.isError) {
    const gone = isApiError(group.error) && group.error.type === "not_found";
    return (
      <Empty
        size="md"
        icon={icons.members}
        title={gone ? t("org.group.gone", "This group doesn't exist or was deleted.") : t("org.group.unavailable", "This group can't be shown right now.")}
        actions={
          <Button size="sm" onClick={onClose}>
            {t("org.group.back", "Back to groups")}
          </Button>
        }
      />
    );
  }
  const g = group.data;
  const scim = g.source === "scim";
  const manual = g.source === "manual";
  const locked = rights.has("members.rights.update") ? undefined : needs("members.rights.update");

  return (
    <div className="flex flex-col gap-32">
      {unsaved.confirm}
      <KeyValue
        items={[
          { label: t("org.group.source", "Source"), value: groupSourceLabel(g.source) },
          ...(g.external_id ? [{ label: t("org.groups.externalId", "Identity provider id"), value: g.external_id, copy: g.external_id, mono: true }] : []),
          { label: t("org.group.lastSync", "Last sync"), value: g.synced_at ? formatDate(g.synced_at) : common.none() },
          { label: t("org.group.created", "Created"), value: formatDate(g.created_at) },
          { label: t("org.group.id", "Group id"), value: g.id, copy: g.id, mono: true },
        ]}
      />
      {scim ? (
        <Text variant="small" tone="secondary">
          {t("org.group.scimManaged", "Your identity provider manages this group through SCIM; change its name and members there.")}
        </Text>
      ) : (
        <Details org={org} group={g} locked={locked} onEdited={onDetails} />
      )}
      <Grants key={JSON.stringify(g.grants)} org={org} group={g} locked={locked} onEdited={onGrants} />
      <People org={org} group={g} manual={manual} locked={locked} />
      {g.rules.length > 0 && (
        <Section
          title={t("org.group.rules", "Sign-in rules")}
          description={t("org.group.rulesHint", "Single sign-on rules naming this group set roles at each sign-in.")}
          actions={
            <Button size="sm" onClick={() => void navigate({ to: "/settings/orgs/$org/security", params: { org } })}>
              {t("org.group.editRules", "Edit rules")}
            </Button>
          }
          spacing="none"
        >
          <Rules org={org} rules={g.rules} />
        </Section>
      )}
      {!scim && rights.has("members.rights.update") && (
        <Section
          title={t("org.group.delete", "Delete group")}
          description={
            manual
              ? t("org.group.deleteHint", "Its members leave it and lose what it gives them.")
              : t("org.group.deleteSsoHint", "Its members lose what it gives; a sign-in naming it makes it again.")
          }
          spacing="none"
        >
          <div className="flex">
            <Button variant="danger-secondary" size="sm" onClick={() => setDeleting(true)}>
              {t("org.group.delete", "Delete group")}
            </Button>
          </div>
        </Section>
      )}
      <DialogScope open={deleting}>
        <DeleteDialog org={org} group={g} open={deleting} onOpenChange={setDeleting} onDeleted={() => leaveUnsaved(onClose)} />
      </DialogScope>
    </div>
  );
}

interface EditProps {
  org: string;
  group: GroupDetail;
  locked: string | undefined;
  onEdited: (edited: boolean) => void;
}

function useReportEdited(edited: boolean, onEdited: (edited: boolean) => void) {
  useLayoutEffect(() => {
    onEdited(edited);
    return () => onEdited(false);
  }, [edited, onEdited]);
}

function Details({ org, group, locked, onEdited }: EditProps) {
  const [name, setName] = useState(group.name);
  const [external, setExternal] = useState(group.external_id ?? "");
  const changed = name.trim() !== group.name || (group.source === "sso" && external.trim() !== (group.external_id ?? ""));
  const save = useApiMutation({
    mutationFn: async () =>
      data(
        await api.PATCH("/platform/v1/orgs/{org}/groups/{group}", {
          params: { path: { org, group: group.id } },
          body: { name: name.trim(), ...(group.source === "sso" ? { external_id: external.trim() } : {}) },
        }),
      ),
    invalidates: invalidations(org),
    onSuccess: () => toast.success(t("org.group.saved", "Group saved")),
  });
  // Saved is saved, before the group is read again.
  useReportEdited(changed && !(save.data?.name === name.trim() && (save.data.external_id ?? "") === external.trim()), onEdited);
  return (
    <Section title={t("org.group.details", "Details")} spacing="none">
      <div className="flex flex-col gap-16">
        <Input
          label={common.name()}
          value={name}
          onChange={(e) => setName(e.target.value)}
          error={fieldError(save.error, "name")}
          {...(locked ? { description: locked } : {})}
          maxLength={256}
          disabled={!!locked}
        />
        {group.source === "sso" && (
          <Input
            label={t("org.groups.externalId", "Identity provider id")}
            description={t("org.groups.externalIdHint", "The value the group claim carries for this group.")}
            value={external}
            onChange={(e) => setExternal(e.target.value)}
            error={fieldError(save.error, "external_id")}
            maxLength={256}
            disabled={!!locked}
          />
        )}
        {changed && !locked && (
          <div className="flex gap-8">
            <Button size="sm" variant="primary" loading={save.isPending} onClick={() => save.mutate()}>
              {common.save()}
            </Button>
            <Button
              size="sm"
              onClick={() => {
                setName(group.name);
                setExternal(group.external_id ?? "");
              }}
            >
              {common.cancel()}
            </Button>
          </div>
        )}
      </div>
    </Section>
  );
}

const NO_ROLE = "none";

type Draft = { role: string | null; projects: GroupProject[] };
const savedGrants = (group: GroupDetail): Draft => ({ role: group.grants.role ?? null, projects: group.grants.projects ?? [] });

function Grants({ org, group, locked, onEdited }: EditProps) {
  const roles = useRoles(org);
  const cat = useCatalogue(org);
  const giver = useOrgGiver(org);
  // A role in a project comes from here only with rights its giver holds in every project, whichever it is.
  const inProjects = { held: giver.everyProject ?? new Set<string>(), isOwner: giver.isOwner };
  const orgRoles = rolesOfScope(roles, "org").filter((r) => r.id !== "owner");
  const projectRoles = rolesOfScope(roles, "project");
  const projects = useQuery(orgProjectsQuery(org)).data ?? [];
  const [draft, setDraft] = useState<Draft>(() => savedGrants(group));
  const changed = JSON.stringify(draft) !== JSON.stringify(savedGrants(group));
  const save = useApiMutation({
    mutationFn: async () => data(await api.PUT("/platform/v1/orgs/{org}/groups/{group}/grants", { params: { path: { org, group: group.id } }, body: draft })),
    invalidates: [...invalidations(org), ["orgs", org, "members"], ["orgs", org, "projects"], ["session"]],
    onSuccess: () => toast.success(t("org.group.grantsSaved", "What {name} gives is saved", { name: group.name })),
  });
  useReportEdited(changed && !(save.data && JSON.stringify(savedGrants(save.data)) === JSON.stringify(draft)), onEdited);
  const rows = draft.projects;
  const used = new Set(rows.map((p) => p.project));
  const free = projects.filter((p) => !used.has(p.id));
  const setRow = (i: number, change: Partial<GroupProject>) => setDraft({ ...draft, projects: rows.map((p, j) => (j === i ? { ...p, ...change } : p)) });
  const nameOf = (id: string) => projects.find((p) => p.id === id)?.name ?? id;
  return (
    <Section
      title={t("org.group.gives", "What it gives")}
      description={t("org.group.givesHint", "Its members hold this beside their own roles; changes apply at once.")}
      spacing="none"
    >
      <div className="flex flex-col gap-12">
        {locked && (
          <Text variant="small" tone="secondary">
            {locked}
          </Text>
        )}
        <RolePicker
          appearance="select"
          label={t("org.group.orgRole", "Organization role")}
          fullWidth
          withDescription
          disabled={!!locked}
          value={draft.role ?? NO_ROLE}
          onValueChange={(v) => setDraft({ ...draft, role: v === NO_ROLE ? null : v })}
          roles={[{ value: NO_ROLE, label: t("org.ssoGroups.noRole", "No organization role"), apart: true }, ...roleOptions(cat, orgRoles, giver)]}
        />
        {rows.map((p, i) => (
          <div key={p.project} className="flex flex-wrap items-end gap-8">
            <div className="min-w-0 flex-1">
              <Select
                aria-label={t("org.group.projectN", "Project {n}", { n: i + 1 })}
                disabled={!!locked}
                value={p.project}
                onValueChange={(v) => setRow(i, { project: v, models: null })}
                options={[{ value: p.project, label: nameOf(p.project) }, ...free.map((x) => ({ value: x.id, label: x.name }))]}
              />
            </div>
            <RolePicker
              appearance="select"
              aria-label={t("org.group.projectRoleN", "Role in project {n}", { n: i + 1 })}
              disabled={!!locked}
              value={p.role}
              onValueChange={(v) => setRow(i, { role: v })}
              roles={roleOptions(cat, projectRoles, inProjects)}
            />
            {!locked && (
              <Button
                size="md"
                variant="ghost"
                icon={icons.close}
                aria-label={t("org.group.removeProject", "Remove {project}", { project: nameOf(p.project) })}
                onClick={() => setDraft({ ...draft, projects: rows.filter((_, j) => j !== i) })}
              />
            )}
            <GroupModels
              org={org}
              project={p.project}
              label={t("org.group.projectModelsN", "Models in project {n}", { n: i + 1 })}
              value={p.models ?? []}
              none={Array.isArray(p.models) && p.models.length === 0}
              disabled={!!locked}
              onChange={(models) => setRow(i, { models: models.length ? models : null })}
            />
          </div>
        ))}
        {rows.length > 0 && (
          <Text variant="small" tone="secondary">
            {t("org.group.modelsHint", "A model list limits only people the group alone makes members of a project; with several groups, their lists add up.")}
          </Text>
        )}
        {!locked && (
          <div className="flex flex-wrap gap-8">
            <Button
              size="sm"
              disabled={!free.length}
              {...(free.length ? {} : { disabledReason: t("org.group.everyProject", "It gives a role in every open project already") })}
              onClick={() => setDraft({ ...draft, projects: [...rows, ...free.slice(0, 1).map((p) => ({ project: p.id, role: "developer" }))] })}
            >
              {t("org.group.addProject", "Add a project")}
            </Button>
            {changed && (
              <>
                <Button size="sm" variant="primary" loading={save.isPending} onClick={() => save.mutate()}>
                  {common.save()}
                </Button>
                <Button size="sm" onClick={() => setDraft(savedGrants(group))}>
                  {common.cancel()}
                </Button>
              </>
            )}
          </div>
        )}
      </div>
    </Section>
  );
}

/** The models a group lets its members use in a project; none chosen is every model. */
function GroupModels({
  org,
  project,
  label,
  value,
  none,
  disabled,
  onChange,
}: {
  org: string;
  project: string;
  label: string;
  value: string[];
  /** The group lists models, but none is left. */
  none: boolean;
  disabled: boolean;
  onChange: (models: string[]) => void;
}) {
  const catalogue = useQuery(catalogueQuery(org, project));
  const prices = useOrgPrices(org);
  const options = useMemo(() => {
    const known = (catalogue.data ?? []).map((m) => catalogueModelOption(m, prices));
    const missing = value.filter((id) => !known.some((o) => o.value === id)).map((id) => ({ value: id, provider: "", model: id }));
    return [...known, ...missing];
  }, [catalogue.data, prices, value]);
  const providers = useModelPickerProviders(
    org,
    useMemo(() => [...new Set(options.map((o) => o.provider).filter(Boolean))], [options]),
  );
  return (
    <div className="flex w-full flex-col gap-4">
      <ModelPicker
        aria-label={label}
        multiple
        appearance="default"
        size="md"
        fullWidth
        disabled={disabled}
        allLabel={t("org.group.everyModel", "Every model in the catalogue")}
        noneLabel={none ? t("org.group.noModel", "No model") : undefined}
        options={keepChosen(options, value)}
        providers={providers}
        value={value}
        onValueChange={onChange}
      />
      {none && (
        <Text variant="small" tone="secondary">
          {t("org.group.noModels", "No model: the models it listed left the catalogue. Choose some here.")}
        </Text>
      )}
    </div>
  );
}

function People({ org, group, manual, locked }: { org: string; group: GroupDetail; manual: boolean; locked: string | undefined }) {
  const rights = useOrgRights(org);
  const members = useQuery({ ...orgMembersQuery(org), enabled: manual && !locked && rights.has("members.view") });
  const [adding, setAdding] = useState<string | null>(null);
  const add = useApiMutation({
    mutationFn: async (user: string) =>
      data(await api.PUT("/platform/v1/orgs/{org}/groups/{group}/members/{user}", { params: { path: { org, group: group.id, user } } })),
    invalidates: invalidations(org),
    onSuccess: () => setAdding(null),
  });
  const remove = useApiMutation({
    mutationFn: async (user: string) =>
      data(await api.DELETE("/platform/v1/orgs/{org}/groups/{group}/members/{user}", { params: { path: { org, group: group.id, user } } })),
    invalidates: invalidations(org),
  });
  const inGroup = new Set(group.people.map((p) => p.user));
  const candidates = (members.data ?? []).filter((m) => !inGroup.has(m.user.id)).sort((a, b) => compareNames(a.user.name, b.user.name));
  const editable = manual && !locked;
  return (
    <Section
      title={t("org.group.people", "People")}
      description={
        manual
          ? t("org.group.peopleManualHint", "Members you add by hand.")
          : group.source === "scim"
            ? t("org.group.peopleScimHint", "As your identity provider pushes them through SCIM.")
            : t("org.group.peopleSsoHint", "Whoever's last sign-in carried this group in its claim.")
      }
      spacing="none"
    >
      <div className="flex flex-col gap-12">
        {editable && (
          <div className="flex items-end gap-8">
            <div className="min-w-0 flex-1">
              <Combobox
                aria-label={t("org.group.addMember", "Add a member")}
                placeholder={members.isPending ? t("org.ownership.loadingMembers", "Loading members…") : t("org.group.addMember", "Add a member")}
                options={candidates.map((m) => ({
                  value: m.user.id,
                  label: m.user.name,
                  description: m.user.email ?? undefined,
                  leading: <Avatar name={m.user.name} {...(m.user.avatar_url ? { src: m.user.avatar_url } : {})} size={20} decorative />,
                }))}
                value={adding}
                onValueChange={(v: string | null) => setAdding(v)}
              />
            </div>
            <Button
              size="md"
              variant="primary"
              disabled={!adding}
              {...(adding ? {} : { disabledReason: t("org.ownership.chooseMember", "Choose a member") })}
              loading={add.isPending}
              onClick={() => adding && add.mutate(adding)}
            >
              {t("org.group.add", "Add")}
            </Button>
          </div>
        )}
        <Text variant="small" tone="secondary">
          {groupMembersLabel(group.people.length)}
        </Text>
        <List
          aria-label={t("org.group.peopleOf", "People in {name}", { name: group.name })}
          density="compact"
          items={group.people.map((p) => ({
            id: p.user,
            textValue: p.name,
            title: p.name,
            subtitle: p.email ?? undefined,
            leading: <Avatar name={p.name} {...(p.avatar_url ? { src: p.avatar_url } : {})} size={20} decorative />,
            meta: p.member ? undefined : <Badge tone="warning">{t("org.group.notMember", "Not a member")}</Badge>,
            actions: editable ? (
              <Button
                size="xs"
                variant="ghost"
                icon={icons.close}
                aria-label={t("org.group.removePerson", "Remove {name} from the group", { name: p.name })}
                loading={remove.isPending && remove.variables === p.user}
                onClick={() => remove.mutate(p.user)}
              />
            ) : undefined,
          }))}
          empty={
            <Empty
              size="compact"
              title={t("org.group.nobody", "Nobody in it yet")}
              description={
                manual
                  ? t("org.group.nobodyManualHint", "Add members above.")
                  : t("org.group.nobodyIdpHint", "People appear here once your identity provider puts them in it.")
              }
            />
          }
        />
      </div>
    </Section>
  );
}

function Rules({ org, rules }: { org: string; rules: GroupRule[] }) {
  const roles = useRoles(org);
  const projects = useQuery(orgProjectsQuery(org));
  const roleName = (id: string) => roles?.find((r) => r.id === id)?.name ?? id;
  const projectName = (id: string) => projects.data?.find((p) => p.id === id)?.name ?? id;
  return (
    <List
      aria-label={t("org.group.rules", "Sign-in rules")}
      density="compact"
      wrapSubtitle
      items={rules.map((r, i) => ({
        id: String(i),
        textValue: r.role ?? "",
        title: r.role ? t("org.group.ruleRole", "Organization role: {role}", { role: roleName(r.role) }) : t("org.group.ruleNoRole", "No organization role"),
        subtitle: r.projects?.length
          ? r.projects.map((p) => t("org.group.ruleProject", "{project} as {role}", { project: projectName(p.project), role: roleName(p.role) })).join(", ")
          : undefined,
      }))}
    />
  );
}

function DeleteDialog({
  org,
  group,
  open,
  onOpenChange,
  onDeleted,
}: {
  org: string;
  group: GroupDetail;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onDeleted: () => void;
}) {
  const remove = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/groups/{group}", { params: { path: { org, group: group.id } } });
    },
    invalidates: invalidations(org),
    onSuccess: () => {
      toast(t("org.group.deleted", "{name} deleted", { name: group.name }));
      onDeleted();
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("org.group.deleteConfirm", "Delete group?")}
      description={tRich(
        "org.group.deleteConfirmHint",
        "{count, plural, =0 {Nobody is in {name}.} one {# person leaves {name} and loses what it gives.} other {# people leave {name} and lose what it gives.}}",
        { count: group.people.length, name: <Named>{group.name}</Named> },
      )}
      confirmLabel={t("org.group.delete", "Delete group")}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}
