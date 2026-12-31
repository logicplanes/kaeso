import { useDeferredValue, useEffect, useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrame, Button, DialogScope, Empty, Link, Menu, Tabs, Text, Toolbar, icons } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { CredentialView } from "~/api/generated/types";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { customProvidersQuery } from "~/api/queries/custom-providers";
import { orgUsageQuery } from "~/api/queries/usage";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { useMembership, useOrgRights } from "~/auth/session";
import { LoadFailed } from "~/features/org/load-failed";
import { useOrgPartyName } from "~/features/org/party";
import { docsPage } from "~/format/docs";
import { resolvePeriod } from "~/format/presets";
import { t } from "~/i18n";
import { useOrgMoney } from "~/kaeso/org-money";
import { keyTitle, useProviders, type Providers } from "~/kaeso/providers";
import { patchSearch, type SearchPatch } from "~/search";
import { usePageCreateAction } from "~/shell/create-action";
import { Reach, onPress } from "~/shell/on-press";
import { onTab } from "~/shell/on-tab";
import { OrgHeader } from "~/shell/org-header";
import { toast } from "~/shell/toast";
import { stopped } from "./key-state";
import { arranged, signsIn } from "./provider-key-facts";
import { ProviderKeyList, repairIcon, repairWord } from "./provider-key-list";
import { ProviderKeyBody, ProviderKeySheet } from "./provider-key-sheet";

const ProviderKeyDialog = onPress(
  () => import("~/kaeso/provider-key-dialog"),
  (m) => m.ProviderKeyDialog,
);
const RenameKeyDialog = onPress(
  () => import("./provider-key-dialogs"),
  (m) => m.RenameKeyDialog,
);
const AssignKeyDialog = onPress(
  () => import("./provider-key-dialogs"),
  (m) => m.AssignKeyDialog,
);
const DeleteKeyDialog = onPress(
  () => import("./provider-key-dialogs"),
  (m) => m.DeleteKeyDialog,
);
const CustomProvidersTab = onTab(
  () => import("./custom-providers"),
  (m) => m.CustomProvidersTab,
);

export interface ProvidersSearch {
  tab?: "custom";
  /** Opens Add provider key. */
  add?: true;
  /** The key, or the custom provider, whose sheet is open. */
  key?: string;
  /** Opens Replace for this key, such as from a request its provider refused. */
  replace?: string;
}

export const SEARCH_ABOVE = 8;

const searchWords = (key: CredentialView, catalog: Providers) =>
  [catalog.name(key.provider), key.provider, key.name, key.account ?? "", ...key.projects.map((p) => p.name)].map((w) => w.toLocaleLowerCase());

// Costs that take longer than this don't hold the list: it stands by name then, and stays so when they come.
const COSTS_WAIT_MS = 2_500;

export function OrgProvidersPage({ org, search = {} }: { org: string; search?: ProvidersSearch }) {
  const rights = useOrgRights(org);
  const needs = useNeedsRight(org);
  const navigate = useNavigate();
  const setSearch = (patch: SearchPatch<ProvidersSearch>) =>
    void navigate({ to: "/orgs/$org/providers", params: { org }, search: patchSearch(search, patch), replace: true });
  const canSeeCustom = rights.has("providers.custom.view");
  const canManageCustom = rights.has("providers.custom.manage");
  const tab = search.tab === "custom" && canSeeCustom ? "custom" : "keys";
  const custom = useQuery({ ...customProvidersQuery(org), enabled: canSeeCustom });
  const [addingCustom, setAddingCustom] = useState(false);
  const canView = rights.has("provider_credentials.view");
  const canAdd = rights.has("provider_credentials.create");
  const canChange = rights.has("provider_credentials.replace");
  const canDelete = rights.has("provider_credentials.delete");
  const credentials = useQuery({ ...orgCredentialsQuery(org), enabled: canView });
  const providers = useProviders(org);
  const partyName = useOrgPartyName(org);
  const [adding, setAdding] = useState(!!search.add && canView && canAdd);
  const closeAdd = () => {
    setAdding(false);
    if (search.add) setSearch({ add: undefined });
  };
  const [chosen, setReplacing] = useState<CredentialView | null>(null);
  const replacing = chosen ?? (canChange && search.replace ? credentials.data?.find((k) => k.id === search.replace) : undefined);
  const closeReplace = () => {
    setReplacing(null);
    if (search.replace) setSearch({ replace: undefined });
  };
  const [renaming, setRenaming] = useState<CredentialView | null>(null);
  const [assigning, setAssigning] = useState<CredentialView | null>(null);
  const [deleting, setDeleting] = useState<CredentialView | null>(null);
  const [deleteOpen, setDeleteOpen] = useState(false);
  const [query, setQuery] = useState("");
  const keys = useMemo(() => credentials.data ?? [], [credentials.data]);
  const searchable = keys.length > SEARCH_ABOVE;
  if (!searchable && query) setQuery("");
  const searched = useDeferredValue(searchable ? query : "");
  const words = useMemo(() => keys.map((key) => ({ key, words: searchWords(key, providers) })), [keys, providers]);
  const shown = useMemo(() => {
    const parts = searched.toLocaleLowerCase().split(/\s+/).filter(Boolean);
    return parts.length ? words.filter((k) => parts.every((part) => k.words.some((w) => w.includes(part)))).map((k) => k.key) : keys;
  }, [keys, words, searched]);
  const addLabel = t("orgHome.addProviderKey", "Add provider key");
  const customLabel = t("orgHome.custom.add", "Add custom provider");
  usePageCreateAction(
    tab === "custom"
      ? canManageCustom
        ? { label: customLabel, run: () => setAddingCustom(true) }
        : null
      : canView && canAdd
        ? { label: addLabel, run: () => setAdding(true) }
        : null,
  );
  const tabs = canSeeCustom ? (
    <Reach opens={[CustomProvidersTab]}>
      <Tabs
        variant="pill"
        value={tab}
        onValueChange={(v) => void navigate({ to: "/orgs/$org/providers", params: { org }, search: v === "custom" ? { tab: "custom" } : {}, replace: true })}
      >
        <Tabs.List aria-label={t("orgHome.providers", "Providers")}>
          <Tabs.Tab value="keys" {...(credentials.data ? { count: credentials.data.length } : {})}>
            {t("orgHome.providerKeys", "Provider keys")}
          </Tabs.Tab>
          <Tabs.Tab value="custom" {...(custom.data ? { count: custom.data.length } : {})}>
            {t("orgHome.customProviders", "Custom providers")}
          </Tabs.Tab>
        </Tabs.List>
      </Tabs>
    </Reach>
  ) : undefined;

  const makeDefault = useApiMutation({
    mutationFn: async (k: CredentialView) =>
      data(await api.POST("/platform/v1/orgs/{org}/credentials/{credential}/default", { params: { path: { org, credential: k.id } } })),
    invalidates: [["orgs", org, "credentials"]],
    onSuccess: (k) => toast(t("orgHome.keyMadeDefault", "{name} is the {provider} default", { name: k.name, provider: providers.name(k.provider) })),
  });
  const testKey = useApiMutation({
    mutationFn: async ({ key: k, quiet = false }: { key: CredentialView; quiet?: boolean }) => ({
      key: k,
      quiet,
      check: data(await api.POST("/platform/v1/orgs/{org}/credentials/{credential}/check", { params: { path: { org, credential: k.id } } })),
    }),
    // What the provider said stands in the key's row.
    invalidates: [["orgs", org, "credentials"]],
    onSuccess: ({ key, quiet, check }) => {
      if (quiet && check.result !== "refused" && check.result !== "unreachable") return;
      const names = { name: key.name, provider: providers.name(key.provider) };
      const description = check.detail ? { description: check.detail } : undefined;
      if (check.result === "ok") {
        toast.success(
          typeof check.models === "number"
            ? t("orgHome.keyWorksModels", "{provider} takes {name} and lists {count, plural, one {# model} other {# models}} for it", {
                ...names,
                count: check.models,
              })
            : t("orgHome.keyWorks", "{provider} takes {name}", names),
        );
      } else if (check.result === "refused") {
        toast.error(t("orgHome.keyRefused", "{provider} refused {name}.", names), description);
      } else if (check.result === "unreachable") {
        toast.warning(t("orgHome.keyUnreached", "{provider} couldn't be reached; try again later", names), description);
      } else {
        toast(t("orgHome.keyUnknown", "Only a model request to {provider} confirms {name}", names));
      }
    },
  });
  const runTest = testKey.mutate;
  // A key with a typo is stored like any other, so the provider is asked at once instead of at the first request.
  const checkSaved = (k: CredentialView) => {
    if (canChange && k.auth_method === "api_key") runTest({ key: k, quiet: true });
  };
  const seesCost = canView && rights.has("usage.org.view") && rights.has("costs.org.view");
  const last30 = resolvePeriod({});
  const costs = useQuery({ ...orgUsageQuery(org, last30.from, last30.to, "billed_to"), enabled: seesCost, meta: { quiet: true } });
  const money = useOrgMoney(org);
  const orgName = useMembership(org)?.org_name;
  // Counted, because trying again makes a query without data pending, and what says it failed would go while it does.
  const costsFailed = seesCost && !costs.data && costs.errorUpdateCount > 0;
  const usage = useMemo(() => {
    if (!seesCost || costsFailed) return undefined;
    return costs.data ? new Map(costs.data.map((r) => [r.key, r])) : null;
  }, [seesCost, costsFailed, costs.data]);
  const waits = tab === "keys" && keys.length > 0 && usage === null;
  const [late, setLate] = useState(false);
  useEffect(() => {
    if (!waits) return;
    const timer = setTimeout(() => setLate(true), COSTS_WAIT_MS);
    return () => clearTimeout(timer);
  }, [waits]);
  const everything = useMemo(() => arranged(keys, keys, providers.byName, undefined), [keys, providers]);
  const groups = useMemo(() => arranged(keys, shown, providers.byName, late ? undefined : (usage ?? undefined)), [keys, shown, providers, usage, late]);

  const menu = (k: CredentialView) => {
    const usage = signsIn(k) ? providers.get(k.provider)?.account?.usage_url : undefined;
    if (!canChange && !canDelete && !usage) return null;
    return (
      <Menu>
        <Menu.Trigger>
          <Button
            variant="ghost"
            icon={icons.more}
            aria-label={t("orgHome.actionsForKey", "Actions for {title}", { title: keyTitle(k, providers) })}
            size="xs"
          />
        </Menu.Trigger>
        <Menu.Content align="end">
          {canChange && !k.is_default && (
            <Menu.Item icon={icons.home} onClick={() => makeDefault.mutate(k)}>
              {t("orgHome.makeDefault", "Make default")}
            </Menu.Item>
          )}
          {canChange && (
            <Menu.Item icon={icons.check} onClick={() => runTest({ key: k })}>
              {t("orgHome.testKey", "Test key")}
            </Menu.Item>
          )}
          {canChange && (
            <Menu.Item icon={icons.route} onClick={() => setAssigning(k)}>
              {t("orgHome.assignToProjects", "Assign to projects")}
            </Menu.Item>
          )}
          {canChange && (
            <Menu.Item icon={repairIcon(k)} onClick={() => setReplacing(k)}>
              {repairWord(k)}
            </Menu.Item>
          )}
          {usage && (
            <Menu.LinkItem icon={icons.usage} href={usage} external>
              {t("orgHome.manageUsage", "Manage usage")}
            </Menu.LinkItem>
          )}
          {canChange && (
            <Menu.Item icon={icons.edit} onClick={() => setRenaming(k)}>
              {k.location || k.account_id || k.endpoint ? t("common.edit", "Edit") : t("common.rename", "Rename")}
            </Menu.Item>
          )}
          {canDelete && (
            <Menu.Item
              icon={icons.delete}
              variant="danger"
              onClick={() => {
                setDeleting(k);
                setDeleteOpen(true);
              }}
            >
              {t("common.delete", "Delete")}
            </Menu.Item>
          )}
        </Menu.Content>
      </Menu>
    );
  };
  // Who may not see the custom providers lands on the keys, where a custom provider's id names nothing.
  const opened = search.tab === "custom" ? undefined : search.key;
  const current = keys.find((k) => k.id === opened);
  const others = keys.filter((k) => k.provider === current?.provider && k.id !== current.id);
  const whoRepairs = canChange || !keys.some(stopped) ? "" : needs("provider_credentials.replace");
  const close = () => setSearch({ key: undefined });
  const failed = credentials.isError && keys.length === 0;
  const empty =
    keys.length > 0 ? (
      <Empty
        icon={icons.search}
        title={t("orgHome.noProviderKeysMatch", "No provider keys match “{query}”", { query: query.trim() })}
        description={t("orgHome.searchAnotherProvider", "Search by another provider, key or project name.")}
        actions={
          <Button size="sm" onClick={() => setQuery("")}>
            {t("orgHome.clearSearch", "Clear search")}
          </Button>
        }
      />
    ) : (
      <Empty
        icon={icons.provider}
        title={t("orgHome.noProviderKeys", "No provider keys yet")}
        description={t("orgHome.noProviderKeysHint", "A provider key lets this organization's projects call that provider's models.")}
        actions={
          <>
            {canAdd && (
              <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setAdding(true)}>
                {addLabel}
              </Button>
            )}
            <Link variant="action" href={docsPage("/console/provider-keys")} external>
              {t("orgHome.aboutProviderKeys", "Read about provider keys")}
            </Link>
          </>
        }
      />
    );

  return (
    <>
      <OrgHeader
        org={org}
        page={t("orgHome.providers", "Providers")}
        tabs={tabs}
        actions={
          tab === "custom"
            ? !!custom.data?.length &&
              (canManageCustom ? (
                <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setAddingCustom(true)}>
                  {customLabel}
                </Button>
              ) : null)
            : canView &&
              !(credentials.isSuccess && keys.length === 0) &&
              (canAdd ? (
                <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setAdding(true)}>
                  {addLabel}
                </Button>
              ) : null)
        }
      />
      {tab === "custom" ? (
        <AppFrame.Body padding="list">
          <CustomProvidersTab org={org} adding={addingCustom} onAddingChange={setAddingCustom} opened={search.key} onOpen={(key) => setSearch({ key })} />
        </AppFrame.Body>
      ) : (
        <>
          <AppFrame.Body
            padding="list"
            top={
              canView &&
              (searchable || (costsFailed && keys.length > 0)) && (
                <Toolbar>
                  {searchable && (
                    <Toolbar.Search
                      aria-label={t("orgHome.searchProviderKeys", "Search provider keys")}
                      placeholder={t("orgHome.providerKeyOrProject", "Provider, key or project")}
                      value={query}
                      onValueChange={setQuery}
                    />
                  )}
                  {costsFailed && keys.length > 0 && (
                    <span className="ms-auto flex items-center gap-8">
                      <Text variant="small" tone="secondary" role="status">
                        {t("orgHome.costsFailed", "The costs couldn't load")}
                      </Text>
                      <Button size="sm" leadingIcon={icons.retry} loading={costs.isFetching} onClick={() => void costs.refetch()}>
                        {t("common.tryAgain", "Try again")}
                      </Button>
                    </span>
                  )}
                </Toolbar>
              )
            }
          >
            {!canView ? (
              <Empty
                icon={icons.provider}
                title={t("orgHome.providersHidden", "You can't see the providers here")}
                description={needs("provider_credentials.view")}
              />
            ) : failed ? (
              <LoadFailed query={credentials} title={t("orgHome.providerKeysFailed", "The provider keys couldn't load")} />
            ) : (
              <Reach opens={[ProviderKeyBody, ProviderKeyDialog, DeleteKeyDialog]}>
                <ProviderKeyList
                  all={everything}
                  groups={groups}
                  providers={providers}
                  orgName={orgName}
                  usage={usage}
                  money={money}
                  from={last30.from}
                  loading={credentials.isPending || (waits && !late)}
                  activeId={opened}
                  onOpen={(key) => setSearch({ key })}
                  onRepair={canChange ? setReplacing : undefined}
                  whoRepairs={whoRepairs}
                  menu={menu}
                  empty={empty}
                />
              </Reach>
            )}
          </AppFrame.Body>
        </>
      )}
      {canView && (
        <ProviderKeySheet
          open={!!opened}
          shown={current}
          oneOfMany={others.length > 0}
          loading={credentials.isPending}
          failed={failed ? credentials : undefined}
          providers={providers}
          actions={current && menu(current)}
          onClose={close}
        >
          {current && (
            <ProviderKeyBody
              key={current.id}
              org={org}
              credential={current}
              others={others}
              providers={providers}
              usage={usage}
              money={money}
              addedBy={t("orgHome.addedOnBy", "{date} by {name}", { date: formatDate(current.created_at), name: partyName(current.created_by) })}
              onRepair={canChange ? () => setReplacing(current) : undefined}
              onTest={canChange ? () => runTest({ key: current }) : undefined}
              testing={testKey.isPending && testKey.variables.key.id === current.id}
              onAssign={canChange ? () => setAssigning(current) : undefined}
              whoRepairs={whoRepairs}
              onClose={close}
            />
          )}
        </ProviderKeySheet>
      )}
      {adding && <ProviderKeyDialog org={org} keys={keys} onSaved={checkSaved} onClose={closeAdd} />}
      {replacing && <ProviderKeyDialog org={org} keys={keys} replace={replacing} onSaved={checkSaved} onClose={closeReplace} />}
      {renaming && <RenameKeyDialog org={org} credential={renaming} onClose={() => setRenaming(null)} />}
      {assigning && <AssignKeyDialog org={org} credential={assigning} keys={keys} onClose={() => setAssigning(null)} />}
      {deleting && (
        <DialogScope open={deleteOpen}>
          <DeleteKeyDialog
            org={org}
            credential={deleting}
            keys={keys}
            open={deleteOpen}
            onClose={() => setDeleteOpen(false)}
            onDeleted={() => search.key === deleting.id && setSearch({ key: undefined })}
          />
        </DialogScope>
      )}
    </>
  );
}
