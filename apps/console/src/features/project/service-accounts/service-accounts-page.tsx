import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrame, Badge, Button, Empty, Input, Link, List, StepDialog, Text, icons } from "@logicplanes/kaeso-ui";
import { docsPage } from "~/format/docs";
import { ScopeTabs } from "~/kaeso/scope-tabs";
import { toast } from "~/shell/toast";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import { allKeysQuery } from "~/api/queries/keys";
import { serviceAccountsQuery } from "~/api/queries/members";
import { useApiMutation } from "~/auth/mutation";
import { useCatalogue } from "~/kaeso/catalogue";
import { grantLabel, type Grant } from "~/kaeso/grant";
import { GrantEditor } from "~/kaeso/rights-editor";
import { rolesOfScope, useRoles } from "~/kaeso/roles";
import { usePageCreateAction } from "~/shell/create-action";
import { ProjectHeader } from "~/shell/project-header";
import { usePartyName } from "../keys/party";
import { ServiceAccountSheet } from "./service-account-sheet";
import { useProjectRights } from "~/auth/rights";
import { useProjectGiver } from "~/auth/givers";
import { useNeedsRight } from "~/auth/needs-right";
import { t } from "~/i18n";
import { compareNames } from "~/format/collate";
import { LoadFailed } from "~/features/org/load-failed";
import { common } from "~/i18n/common";
import { patchSearch, type SearchPatch } from "~/search";

export type ServiceAccountsSearch = { account?: string; scope?: "archived" | "all"; create?: boolean };

export function ServiceAccountsPage({ org, project, search }: { org: string; project: string; search: ServiceAccountsSearch }) {
  const needs = useNeedsRight(org, project);
  const navigate = useNavigate();
  const rights = useProjectRights(org, project);
  const scope = search.scope ?? "active";
  const accounts = useQuery(serviceAccountsQuery(org, project, scope !== "active"));
  const keys = useQuery({ ...allKeysQuery(org, project), enabled: rights.has("keys.all.view") });
  const partyName = usePartyName(org, project);
  const [creating, setCreating] = useState(!!search.create);
  const canCreate = rights.has("service_accounts.create");
  const reason = canCreate ? undefined : needs("service_accounts.create");
  usePageCreateAction({ label: t("project.serviceAccounts.create", "Create service account"), run: () => setCreating(true), disabledReason: reason });

  const setSearch = (patch: SearchPatch<ServiceAccountsSearch>) => {
    void navigate({
      to: "/orgs/$org/projects/$project/service-accounts",
      params: { org, project },
      search: patchSearch(search, patch, ["create"]),
      replace: true,
    });
  };

  const list = useMemo(
    () => [...(accounts.data ?? [])].filter((a) => scope !== "archived" || a.archived_at).sort((a, b) => compareNames(a.name, b.name)),
    [accounts.data, scope],
  );
  const keyCount = (id: string) => (keys.data ?? []).filter((k) => k.principal.kind === "service_account" && k.principal.id === id).length;
  const items = list.map((a) => {
    const n = keyCount(a.id);
    return {
      id: a.id,
      textValue: a.name,
      title: a.name,
      subtitle: a.created_by ? t("project.serviceAccounts.createdBy", "Created by {name}", { name: partyName({ kind: "user", id: a.created_by }) }) : undefined,
      meta: (
        <span className="flex items-center gap-8">
          {a.archived_at && <Badge>{common.archived()}</Badge>}
          {keys.data && (
            <Text variant="small" tone="secondary" tabular>
              {t("project.serviceAccounts.keyCount", "{count, plural, one {# key} other {# keys}}", { count: n })}
            </Text>
          )}
          <Badge>{grantLabel(a.grant)}</Badge>
        </span>
      ),
      date: formatDate(a.created_at),
    };
  });

  const bare = accounts.isSuccess && list.length === 0 && scope !== "archived";
  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("project.serviceAccounts.title", "Service accounts")}
        path="service-accounts"
        tabs={
          <ScopeTabs
            label={t("project.serviceAccounts.title", "Service accounts")}
            value={scope}
            onChange={(v) => setSearch({ scope: v === "active" ? undefined : v })}
          />
        }
        actions={
          bare ? undefined : (
            <Button
              size="sm"
              variant="primary"
              leadingIcon={icons.add}
              disabled={!canCreate}
              {...(reason ? { disabledReason: reason } : {})}
              onClick={() => setCreating(true)}
            >
              {t("project.serviceAccounts.create", "Create service account")}
            </Button>
          )
        }
      />
      <AppFrame.Body padding="list">
        {accounts.isError ? (
          <LoadFailed query={accounts} title={t("project.serviceAccounts.listFailed", "The service accounts couldn't load")} size="md" />
        ) : (
          <List
            aria-label={t("project.serviceAccounts.title", "Service accounts")}
            items={items}
            loading={accounts.isPending}
            onOpen={(item) => setSearch({ account: item.id })}
            ghost={{ meta: 1 }}
            empty={
              scope === "archived" ? (
                <Empty
                  title={t("project.serviceAccounts.noneArchived", "No archived service accounts")}
                  description={t(
                    "project.serviceAccounts.noneArchivedHint",
                    "Archived service accounts stay here with their history; their keys were archived too.",
                  )}
                />
              ) : (
                <Empty
                  title={t("project.serviceAccounts.none", "No service accounts yet")}
                  description={t("project.serviceAccounts.noneHint", "Give a deployment or a pipeline keys that outlast the people who made them.")}
                  actions={
                    <>
                      <Button
                        variant="primary"
                        leadingIcon={icons.add}
                        disabled={!canCreate}
                        {...(reason ? { disabledReason: reason } : {})}
                        onClick={() => setCreating(true)}
                      >
                        {t("project.serviceAccounts.create", "Create service account")}
                      </Button>
                      <Link variant="action" href={docsPage("/console/members-and-roles")} external>
                        {t("project.serviceAccounts.readAbout", "Read about service accounts")}
                      </Link>
                    </>
                  }
                />
              )
            }
          />
        )}
      </AppFrame.Body>
      <ServiceAccountSheet org={org} project={project} accountId={search.account} onClose={() => setSearch({ account: undefined })} />
      {creating && (
        <CreateServiceAccountDialog
          org={org}
          project={project}
          onClose={() => {
            setCreating(false);
            if (search.create) setSearch({});
          }}
          onCreated={(id) => setSearch({ account: id })}
        />
      )}
    </>
  );
}

function CreateServiceAccountDialog({
  org,
  project,
  onClose,
  onCreated,
}: {
  org: string;
  project: string;
  onClose: () => void;
  onCreated: (id: string) => void;
}) {
  const giver = useProjectGiver(org, project);
  const cat = useCatalogue(org);
  const roles = useRoles(org);
  const [name, setName] = useState("");
  const [grant, setGrant] = useState<Grant>({ role: "developer", rights_added: [], rights_removed: [] });
  const create = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/service-accounts", {
          params: { path: { org, project } },
          body: { name: name.trim(), ...grant },
        }),
      ),
    invalidates: [["orgs", org, "projects", project, "service-accounts"]],
    onSuccess: (a) => {
      toast(t("project.serviceAccounts.created", "Service account {name} created", { name: a.name }));
      onClose();
      onCreated(a.id);
    },
  });
  return (
    <StepDialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("project.serviceAccounts.create", "Create service account")}
      submitLabel={t("project.serviceAccounts.create", "Create service account")}
      submitting={create.isPending}
      onSubmit={() => name.trim() && create.mutate()}
      refusedStep={create.error?.param === "name" ? "name" : undefined}
      size="md"
      steps={[
        {
          id: "name",
          title: t("project.serviceAccounts.whatUses", "What uses it?"),
          description: t("project.serviceAccounts.whatUsesHint", "A service or a job, like checkout-production; you create its keys next."),
          blockedReason: name.trim() ? undefined : t("project.serviceAccounts.giveName", "Give it a name"),
          content: (
            <Input
              label={common.name()}
              placeholder={t("project.serviceAccounts.nameExample", "checkout-production")}
              value={name}
              onChange={(e) => {
                setName(e.target.value);
                if (create.isError) create.reset();
              }}
              error={fieldError(create.error, "name")}
              autoFocus
              maxLength={100}
            />
          ),
        },
        {
          id: "rights",
          title: t("project.serviceAccounts.whatCan", "What can its keys do?"),
          description: t("project.serviceAccounts.whatCanHint", "Its role in this project; its keys act with it."),
          content: <GrantEditor cat={cat} scope="project" roles={rolesOfScope(roles, "project")} value={grant} onChange={setGrant} giver={giver} />,
        },
      ]}
    />
  );
}
