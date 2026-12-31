import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AlertDialog, Button, DialogScope, Empty, KeyDisplay, List, Menu, Section, Select, Text, Toolbar, icons, type ListGroup } from "@logicplanes/kaeso-ui";
import { ScopeTabs, type Scope } from "~/kaeso/scope-tabs";
import { toast } from "~/shell/toast";
import { api, data } from "~/api/client";
import type { KeyView } from "~/api/generated/types";
import { myKeysQuery } from "~/api/queries/me";
import { useApiMutation } from "~/auth/mutation";
import { useMemberships } from "~/auth/session";
import { LoadFailed } from "~/features/org/load-failed";
import { asKeyState } from "~/features/project/keys/party";
import { expiryText } from "~/features/project/keys/expiry";
import { projectPath } from "~/shell/pages";
import { PageEmpty, PageFilters, RowsLoading, SettingsPage, useNothingAtAll } from "~/shell/settings-page";
import { t } from "~/i18n";
import { LastUsed } from "~/kaeso/last-used";
import { WaitingKeys } from "~/kaeso/key-provisions";
import { findKeys, isKeySort, keySortOptions, type KeySort } from "~/kaeso/key-list";
import { archiveKeyHint } from "~/kaeso/archive-key";

const keyQueries = (key: KeyView, org: string | undefined) => [
  ["me", "keys"],
  ...(org
    ? [
        ["orgs", org, "projects", key.project_id, "keys"],
        ["orgs", org, "projects", key.project_id, "limits"],
      ]
    : []),
];

export type AccountKeysSearch = { sort?: KeySort };

export function AccountKeysPage({ search }: { search: AccountKeysSearch }) {
  const navigate = useNavigate();
  const [query, setQuery] = useState("");
  const memberships = useMemberships();
  const [scope, setScope] = useState<Scope>("active");
  const keys = useQuery(myKeysQuery(scope !== "active"));
  const [archiving, setArchiving] = useState<KeyView | null>(null);
  const [archiveOpen, setArchiveOpen] = useState(false);
  const where = useMemo(() => {
    const map = new Map<string, { org: string; label: string }>();
    for (const m of memberships)
      for (const p of m.projects) map.set(p.id, { org: m.org_id, label: memberships.length > 1 ? `${m.org_name} / ${p.name}` : p.name });
    return map;
  }, [memberships]);
  const readOnly = new Set(memberships.filter((m) => m.org_state === "scheduled_for_deletion").map((m) => m.org_id));

  const act = useApiMutation({
    mutationFn: async ({ key, action }: { key: KeyView; action: "disable" | "enable" }) => {
      const params = { params: { path: { key: key.id } } };
      if (action === "disable") return data(await api.POST("/platform/v1/me/keys/{key}/disable", params));
      return data(await api.POST("/platform/v1/me/keys/{key}/enable", params));
    },
    invalidates: ({ key }) => keyQueries(key, where.get(key.project_id)?.org),
    onSuccess: (k, { action }) =>
      toast(
        action === "disable" ? t("account.keyDisabled", "{name} disabled", { name: k.name }) : t("account.keyEnabled", "{name} enabled", { name: k.name }),
        {
          // One toast per key: toggling it again replaces the toast, whose Undo would otherwise undo an older state.
          id: `key-state:${k.id}`,
          action: { label: t("keys.undo", "Undo"), onClick: () => act.mutate({ key: k, action: action === "disable" ? "enable" : "disable" }) },
        },
      ),
  });
  const archive = (k: KeyView) => {
    setArchiving(k);
    setArchiveOpen(true);
  };

  const fetched = keys.data ?? [];
  const { none, unsure } = useNothingAtAll(keys, scope === "active", myKeysQuery(true));
  const list = findKeys(scope === "all" ? fetched : fetched.filter((k) => k.state === scope), query, search.sort);
  const groups: ListGroup[] = [...new Set(list.map((k) => k.project_id))].map((projectId) => {
    const items = list.filter((k) => k.project_id === projectId);
    return {
      id: projectId,
      title: where.get(projectId)?.label ?? projectId,
      count: items.length,
      items: items.map((k) => {
        const expiry = expiryText(k);
        return {
          id: k.id,
          textValue: k.name,
          title: k.name,
          subtitle: <KeyDisplay redacted={k.redacted} state={asKeyState(k.state)} copy={false} {...(k.access !== "inference" ? { access: k.access } : {})} />,
          meta: (
            <Text variant="small" tone={expiry.soon ? "warning" : "secondary"}>
              {expiry.text}
            </Text>
          ),
          date: <LastUsed at={k.last_used_at} />,
          actions:
            k.state === "archived" || readOnly.has(where.get(k.project_id)?.org ?? "") ? undefined : (
              <Menu>
                <Menu.Trigger>
                  <Button variant="ghost" icon={icons.more} aria-label={t("account.keyActions", "Actions for {name}", { name: k.name })} size="xs" />
                </Menu.Trigger>
                <Menu.Content align="end">
                  {k.state === "disabled" ? (
                    <Menu.Item icon={icons.success} onClick={() => act.mutate({ key: k, action: "enable" })}>
                      {t("account.enable", "Enable")}
                    </Menu.Item>
                  ) : (
                    k.state === "active" && (
                      <Menu.Item icon={icons.blocked} onClick={() => act.mutate({ key: k, action: "disable" })}>
                        {t("account.disable", "Disable")}
                      </Menu.Item>
                    )
                  )}
                  <Menu.Item icon={icons.delete} variant="danger" onClick={() => archive(k)}>
                    {t("common.archive", "Archive")}
                  </Menu.Item>
                </Menu.Content>
              </Menu>
            ),
        };
      }),
    };
  });

  return (
    <SettingsPage title={t("account.apiKeys", "API keys")} context={t("account.title", "Account")}>
      <div className="mb-40 empty:mb-0">
        <WaitingKeys />
      </div>
      {none || unsure ? (
        <Section spacing="settings" title={t("account.yourKeys", "Your keys")}>
          {unsure ? (
            <RowsLoading rows={3} />
          ) : (
            <PageEmpty
              icon={icons.key}
              title={t("account.noKeys", "No keys yet")}
              description={t("account.noKeysHint", "Create keys on a project's API keys page; they're listed here across projects.")}
            />
          )}
        </Section>
      ) : (
        <>
          <PageFilters
            tabs={<ScopeTabs label={t("account.yourKeys", "Your keys")} value={scope} onChange={setScope} />}
            end={
              <Select
                aria-label={t("keys.sort", "Sort")}
                size="sm"
                icon={icons.sort}
                value={search.sort ?? "name"}
                onValueChange={(v) => void navigate({ to: "/settings/account/keys", search: isKeySort(v) ? { sort: v } : {}, replace: true })}
                options={keySortOptions()}
              />
            }
          >
            <Toolbar.Search
              aria-label={t("keys.search", "Search keys")}
              placeholder={t("keys.nameOrKey", "Name or key")}
              value={query}
              onValueChange={setQuery}
            />
          </PageFilters>
          <List
            aria-label={t("account.yourKeys", "Your keys")}
            groups={groups}
            loading={keys.isPending}
            ghost={{ meta: 1 }}
            onOpen={(item) => {
              const key = list.find((k) => k.id === item.id);
              const org = key && where.get(key.project_id)?.org;
              if (key && org) void navigate({ href: `${projectPath(org, key.project_id)}/keys?key=${key.id}` });
            }}
            empty={
              keys.isError ? (
                <LoadFailed query={keys} title={t("account.keysFailed", "Your keys couldn't load")} size="md" />
              ) : query.trim() ? (
                <Empty
                  icon={icons.search}
                  title={t("keys.noneForSearch", "No keys match “{query}”", { query: query.trim() })}
                  description={t("keys.noneForSearchHint", "Search by another name or the start of a key.")}
                  actions={
                    <Button size="sm" onClick={() => setQuery("")}>
                      {t("keys.clearSearch", "Clear search")}
                    </Button>
                  }
                />
              ) : (
                <Empty
                  size="card"
                  icon={icons.key}
                  title={scope === "archived" ? t("account.noArchivedKeys", "No archived keys") : t("account.noActiveKeys", "No active keys")}
                  {...(scope === "active" && fetched.length > 0
                    ? { description: t("account.inactiveKeysHint", "Disabled and expired keys are under All.") }
                    : {})}
                />
              )
            }
          />
        </>
      )}
      {archiving && (
        <DialogScope open={archiveOpen}>
          <ArchiveKeyDialog k={archiving} org={where.get(archiving.project_id)?.org} open={archiveOpen} onOpenChange={setArchiveOpen} />
        </DialogScope>
      )}
    </SettingsPage>
  );
}

function ArchiveKeyDialog({ k, org, open, onOpenChange }: { k: KeyView; org: string | undefined; open: boolean; onOpenChange: (open: boolean) => void }) {
  const archive = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/me/keys/{key}/archive", { params: { path: { key: k.id } } })),
    invalidates: keyQueries(k, org),
    onSuccess: (archived) => {
      onOpenChange(false);
      toast(t("account.keyArchived", "{name} archived", { name: archived.name }));
    },
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("account.archiveKeyConfirm", "Archive key?")}
      description={archiveKeyHint(k, undefined)}
      confirmLabel={t("account.archiveKey", "Archive key")}
      loading={archive.isPending}
      onConfirm={() => archive.mutateAsync()}
    />
  );
}
