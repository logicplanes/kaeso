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
import { t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";
import { compareNames } from "~/format/collate";
import { LoadFailed } from "~/features/org/load-failed";
import { common } from "~/i18n/common";
import { patchSearch, type SearchPatch } from "~/search";
import { usePhone } from "~/shell/use-phone";

export type ServiceAccountsSearch = { account?: string; scope?: "archived" | "all"; create?: boolean };

export function ServiceAccountsPage({ org, project, search }: { org: string; project: string; search: ServiceAccountsSearch }) {
  const navigate = useNavigate();
  const rights = useProjectRights(org, project);
  const scope = search.scope ?? "active";
  const accounts = useQuery(serviceAccountsQuery(org, project, scope !== "active"));
  const keys = useQuery({ ...allKeysQuery(org, project), enabled: rights.has("keys.all.view") });
  const partyName = usePartyName(org, project);
  const [creating, setCreating] = useState(!!search.create);
  const canCreate = rights.has("service_accounts.create");
  usePageCreateAction(canCreate ? { label: t("project.serviceAccounts.create", "Create service account"), run: () => setCreating(true) } : null);

  const setSearch = (patch: SearchPatch<ServiceAccountsSearch>) => {
    void navigate({
      to: "/orgs/$org/projects/$project/service-accounts",
      params: { org, project },
      search: patchSearch(search, patch, ["create"]),
      replace: true,
    });
  };

  const phone = usePhone();
  const list = useMemo(
    () => [...(accounts.data ?? [])].filter((a) => scope !== "archived" || a.archived_at).sort((a, b) => compareNames(a.name, b.name)),
    [accounts.data, scope],
  );
  const keyCount = (id: string) => (keys.data ?? []).filter((k) => k.principal.kind === "service_account" && k.principal.id === id).length;
  const items = list.map((a) => {
    const n = keyCount(a.id);
    const count = keys.data && t("project.serviceAccounts.keyCount", "{count, plural, one {# key} other {# keys}}", { count: n });
    return {
      id: a.id,
      textValue: a.name,
      title: a.name,
      subtitle: a.created_by ? t("project.serviceAccounts.createdBy", "Created by {name}", { name: partyName({ kind: "user", id: a.created_by }) }) : undefined,
      meta: (
        <span className="flex min-w-0 items-center gap-8">
          {a.archived_at && <Badge>{common.archived()}</Badge>}
          {count && !phone && (
            <Text variant="small" tone="secondary" tabular>
              {count}
            </Text>
          )}
          <Badge shrink>{grantLabel(a.grant)}</Badge>
        </span>
      ),
      // Under the role a phone has room for one fact: its keys say more than the day it was made.
      date: phone && count ? count : formatDate(a.created_at),
    };
  });

  // Not even an archived one, so there is nothing to choose between.
  const nothing = useQuery(serviceAccountsQuery(org, project, true)).data?.length === 0;
  const bare = nothing || (accounts.isSuccess && list.length === 0 && scope !== "archived");
  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("project.serviceAccounts.title", "Service accounts")}
        path="service-accounts"
        tabs={
          !nothing && (
            <ScopeTabs
              label={t("project.serviceAccounts.title", "Service accounts")}
              value={scope}
              onChange={(v) => setSearch({ scope: v === "active" ? undefined : v })}
            />
          )
        }
        actions={
          bare ? undefined : canCreate ? (
            <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setCreating(true)}>
              {t("project.serviceAccounts.create", "Create service account")}
            </Button>
          ) : null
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
            activeRowId={search.account}
            onOpen={(item) => setSearch({ account: item.id })}
            ghost={{ meta: 1 }}
            empty={
              scope === "archived" && !nothing ? (
                <Empty
                  icon={icons.serviceAccount}
                  title={t("project.serviceAccounts.noneArchived", "No archived service accounts")}
                  description={t(
                    "project.serviceAccounts.noneArchivedHint",
                    "Archived service accounts stay here with their history; their keys were archived too.",
                  )}
                />
              ) : (
                <Empty
                  icon={icons.serviceAccount}
                  title={t("project.serviceAccounts.none", "No service accounts yet")}
                  description={t("project.serviceAccounts.noneHint", "Give a deployment or a pipeline keys that outlast the people who made them.")}
                  actions={
                    <>
                      {canCreate && (
                        <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setCreating(true)}>
                          {t("project.serviceAccounts.create", "Create service account")}
                        </Button>
                      )}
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
  const unsaved = useEdited([name, grant]);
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
      unsaved={unsaved}
      title={t("project.serviceAccounts.create", "Create service account")}
      submitLabel={t("project.serviceAccounts.create", "Create service account")}
      submitting={create.isPending}
      refusedStep={create.error?.param === "name" ? "account" : undefined}
      onSubmit={() => name.trim() && create.mutate()}
      size="md"
      steps={[
        {
          id: "account",
          description: t("project.serviceAccounts.whatUsesHint", "For a service or a job; you create its keys next."),
          blockedReason: name.trim() ? undefined : t("project.serviceAccounts.giveName", "Give it a name"),
          content: (
            <div className="flex flex-col gap-16">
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
              <GrantEditor cat={cat} scope="project" roles={rolesOfScope(roles, "project")} value={grant} onChange={setGrant} giver={giver} labelled />
            </div>
          ),
        },
      ]}
    />
  );
}
