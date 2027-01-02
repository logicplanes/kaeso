import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrame, Button, Combobox, Empty, icons, KeyDisplay, Link, List, Menu, Select, Text, Toolbar, type ListGroup } from "@logicplanes/kaeso-ui";
import { keyFilter } from "~/api/queries/keys";
import { projectMembersQuery, serviceAccountsQuery } from "~/api/queries/members";
import { accessLabel, keyStateLabel } from "~/format/labels";
import { expiryDue, expiryText } from "./expiry";
import { usePageCreateAction } from "~/shell/create-action";
import { ScopeTabs } from "~/kaeso/scope-tabs";
import { LoadFailed } from "~/features/org/load-failed";
import { ProjectHeader } from "~/shell/project-header";
import { Reach, onPress } from "~/shell/on-press";
import { useKeyReads } from "./key-reads";
import { KeyBody, KeySheet } from "./key-sheet";
import { asKeyState, serviceAccountName, usePartyLabel } from "./party";
import { useProjectRights } from "~/auth/rights";
import { t } from "~/i18n";
import { PhoneActions } from "~/kaeso/phone-actions";
import { PhoneFilters } from "~/kaeso/phone-filters";
import { common } from "~/i18n/common";
import { useBelowDesktop, useBelowExpiry, useBelowOwners, usePhone } from "~/shell/use-phone";
import { useRowUsage } from "~/kaeso/row-usage";
import { patchSearch, type SearchPatch } from "~/search";
import { LastUsed } from "~/kaeso/last-used";
import { ProvisionedKeys, WaitingKeys } from "~/kaeso/key-provisions";
import { docsPage } from "~/format/docs";
import { findKeys, isKeySort, keySortOptions, type KeySort } from "~/kaeso/key-list";
import { NameOnItsWay } from "~/kaeso/by-id";
import { toldApart } from "~/kaeso/party";
import { PartyAvatar } from "~/kaeso/party-avatar";

const CreateKeyDialog = onPress(
  () => import("~/kaeso/create-key-flow"),
  (m) => m.CreateKeyDialog,
);
const ConnectToolsDialog = onPress(
  () => import("./connect-tools-dialog"),
  (m) => m.ConnectToolsDialog,
);

export type KeysSearch = { key?: string; owner?: string; scope?: "archived" | "all"; sort?: KeySort; create?: boolean; tokenEntry?: string };

const STATES = ["active", "disabled", "expired", "archived"] as const;

export function KeysPage({ org, project, search }: { org: string; project: string; search: KeysSearch }) {
  const navigate = useNavigate();
  const rights = useProjectRights(org, project);
  const [creating, setCreating] = useState(!!search.create);
  const [connecting, setConnecting] = useState(false);
  const reads = useKeyReads(org, project);
  const { everyones } = reads;
  const owner = everyones ? search.owner : undefined;
  const scope = search.scope ?? "active";
  const keys = useQuery(reads.list(keyFilter({ owner, archived: scope !== "active" })));
  const seesMembers = everyones && rights.has("project.members.view");
  const seesAccounts = everyones && rights.has("service_accounts.view");
  const members = useQuery({ ...projectMembersQuery(org, project), enabled: seesMembers });
  const accounts = useQuery({ ...serviceAccountsQuery(org, project), enabled: seesAccounts });
  // The owner filter takes its place from the first frame, so the sort and the search beside it never move when the lists arrive.
  const ownersLoading = (seesMembers && members.isPending) || (seesAccounts && accounts.isPending);
  const partyLabel = usePartyLabel(org, project);
  const canCreate = rights.has("keys.own.create") || rights.has("keys.all.create");
  const opening = CreateKeyDialog.useWaiting();

  usePageCreateAction(canCreate ? { label: t("keys.create", "Create key"), run: () => setCreating(true) } : null);

  const setSearch = (patch: SearchPatch<KeysSearch>) => {
    void navigate({ to: "/orgs/$org/projects/$project/keys", params: { org, project }, search: patchSearch(search, patch, ["create"]), replace: true });
  };

  const phone = usePhone();
  // Below 1280px the header can't hold the title, the tabs and three buttons in one row.
  const wide = !useBelowDesktop();
  const owners = !useBelowOwners();
  // Beside the rail of a small window the names need the room; a key that expires soon says so where it was last used.
  const tight = useBelowExpiry();
  const [query, setQuery] = useState("");
  const list = useMemo(() => findKeys(keys.data ?? [], query, search.sort), [keys.data, query, search.sort]);
  const narrowed = !!owner || !!query.trim();
  const clearFilters = () => {
    setQuery("");
    setSearch({ owner: undefined });
  };
  // Not even an archived one, so there is nothing to choose between.
  const nothing = useQuery({ ...reads.list({ include_archived: true }), enabled: !owner }).data?.length === 0;
  const bare = nothing || (keys.isSuccess && keys.data.length === 0 && !narrowed && scope !== "archived");
  const usage = useRowUsage(
    org,
    project,
    "key",
    (scope === "all" ? STATES : [scope]).flatMap((state) => list.filter((k) => k.state === state).map((k) => k.id)),
  );
  const groups: ListGroup[] = (scope === "all" ? STATES : ([scope] as const))
    .map((state) => ({
      id: state,
      title: keyStateLabel(state),
      count: list.filter((k) => k.state === state).length,
      items: list
        .filter((k) => k.state === state)
        .map((k) => {
          // Every key starts alike: the row shows where they differ.
          const tail = k.redacted.replace(/^sk-kso-/, "");
          const more = k.access !== "inference";
          const expiry = expiryText(k);
          const due = tight ? expiryDue(k) : null;
          const who = partyLabel(k.principal);
          const picture = who.waits ? <span className="w-20 shrink-0" aria-hidden /> : <PartyAvatar kind={k.principal.kind} label={who} decorative={owners} />;
          const expires = (
            <Text variant="small" tone={expiry.soon ? "warning" : "secondary"} truncate>
              {expiry.text}
            </Text>
          );
          return {
            id: k.id,
            textValue: k.name,
            title: k.name,
            subtitle: phone ? (
              <span className="flex min-w-0 items-center gap-6">
                <KeyDisplay className="shrink-0" redacted={tail} state={asKeyState(k.state)} stateBadge={false} copy={false} />
                {["platform", "both"].includes(k.access) && (
                  <Text variant="small" tone="secondary" className="shrink-0">
                    {accessLabel("platform")}
                  </Text>
                )}
                {everyones &&
                  (who.waits ? (
                    <NameOnItsWay />
                  ) : (
                    <Text variant="small" tone="secondary" truncate>
                      {toldApart(who)}
                    </Text>
                  ))}
              </span>
            ) : (
              <KeyDisplay redacted={tail} state={asKeyState(k.state)} stateBadge={false} copy={false} />
            ),
            // What a key may do is the key's: it stands under its name, and on a phone before the owner's.
            note: more && accessLabel(k.access),
            meta: phone ? (
              usage.cells(k.id, k.name)
            ) : (
              <span className="flex items-center gap-24">
                {everyones && !owners && picture}
                {everyones && owners && (
                  <span className="flex w-140 min-w-0 items-center gap-8">
                    {picture}
                    {who.waits ? (
                      <NameOnItsWay />
                    ) : (
                      <Text variant="small" tone="secondary" truncate>
                        {toldApart(who)}
                      </Text>
                    )}
                  </span>
                )}
                {usage.cells(k.id, k.name)}
                {!tight && <span className="flex w-140 min-w-0 justify-end">{expires}</span>}
              </span>
            ),
            // What needs someone soon goes before what already happened.
            date: due ? (
              <Text variant="small" tone={due.tone}>
                {due.text}
              </Text>
            ) : (
              <LastUsed at={k.last_used_at} />
            ),
          };
        }),
    }))
    .filter((g) => g.items.length > 0);

  const ownerOptions = [
    ...(members.data ?? []).map((m) => ({ value: `user:${m.user.id}`, label: m.user.name })),
    ...(accounts.data ?? []).map((a) => ({ value: `sa:${a.id}`, label: serviceAccountName(a.name) })),
  ];

  const ownerFilter = (ownersLoading || ownerOptions.length > 0) && (
    <div className="min-w-0 sm:w-200">
      <Combobox
        aria-label={t("keys.whose", "Whose keys")}
        size={phone ? "md" : "sm"}
        loading={ownersLoading}
        clearable
        placeholder={t("keys.everyones", "Everyone's keys")}
        options={ownerOptions}
        value={owner ?? null}
        onValueChange={(v: string | null) => setSearch({ owner: v ?? undefined })}
      />
    </div>
  );
  const order = (
    <Select
      aria-label={t("keys.sort", "Sort")}
      size={phone ? "md" : "sm"}
      fullWidth={phone}
      icon={icons.sort}
      value={search.sort ?? "name"}
      onValueChange={(v) => setSearch({ sort: isKeySort(v) ? v : undefined })}
      options={keySortOptions()}
    />
  );

  const more = [
    ...(everyones
      ? [{ label: t("keys.identityProviderTokens", "Identity provider tokens"), icon: icons.session, run: () => setSearch({ tokenEntry: "all" }) }]
      : []),
    ...(!bare && rights.has("keys.own.create")
      ? [{ label: t("keys.connectTools", "Connect a coding tool"), icon: icons.agent, run: () => setConnecting(true) }]
      : []),
  ];

  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("keys.title", "API keys")}
        path="keys"
        tabs={!nothing && <ScopeTabs label={t("keys.keys", "Keys")} value={scope} onChange={(v) => setSearch({ scope: v === "active" ? undefined : v })} />}
        actions={
          <Reach opens={[CreateKeyDialog, ConnectToolsDialog]}>
            {phone ? (
              <PhoneActions items={more.map((a) => ({ label: a.label, icon: a.icon, onClick: a.run }))} />
            ) : !wide && more.length > 1 ? (
              <Menu>
                <Menu.Trigger>
                  <Button size="sm" variant="ghost" icon={icons.more} aria-label={t("keys.moreActions", "More actions")} />
                </Menu.Trigger>
                <Menu.Content align="end">
                  {more.map((a) => (
                    <Menu.Item key={a.label} icon={a.icon} onClick={a.run}>
                      {a.label}
                    </Menu.Item>
                  ))}
                </Menu.Content>
              </Menu>
            ) : (
              more.map((a) => (
                <Button key={a.label} size="sm" variant={!bare && canCreate ? "ghost" : "secondary"} onClick={a.run}>
                  {a.label}
                </Button>
              ))
            )}
            {!bare &&
              (canCreate ? (
                <Button size="sm" variant="primary" leadingIcon={icons.add} loading={opening} onClick={() => setCreating(true)}>
                  {t("keys.create", "Create key")}
                </Button>
              ) : null)}
          </Reach>
        }
      />
      <AppFrame.Body
        padding="list"
        top={
          !bare && (
            <Toolbar end={!phone && order}>
              <Toolbar.Search
                aria-label={t("keys.search", "Search keys")}
                placeholder={t("keys.nameOrKey", "Name or key")}
                value={query}
                onValueChange={setQuery}
              />
              {phone ? (
                <PhoneFilters
                  set={
                    owner
                      ? [
                          {
                            id: "owner",
                            label: t("keys.heading.owner", "Owner"),
                            value: ownerOptions.find((o) => o.value === owner)?.label ?? "…",
                            onRemove: () => setSearch({ owner: undefined }),
                          },
                        ]
                      : []
                  }
                >
                  {ownerFilter}
                  {order}
                </PhoneFilters>
              ) : (
                ownerFilter
              )}
            </Toolbar>
          )
        }
      >
        {scope === "active" && !narrowed && (
          <>
            <WaitingKeys project={project} />
            <ProvisionedKeys org={org} project={project} />
          </>
        )}
        {keys.isError ? (
          <LoadFailed query={keys} title={t("keys.listFailed", "The keys couldn't load")} size="md" />
        ) : (
          <Reach opens={[KeyBody]}>
            <List
              aria-label={t("keys.keys", "Keys")}
              {...(scope === "all" ? { groups } : { items: groups.flatMap((g) => g.items) })}
              loading={keys.isPending}
              keepSubtitle
              activeRowId={search.key}
              onOpen={(item) => setSearch({ key: item.id })}
              headings={{
                title: everyones ? t("keys.heading.key", "Key") : t("account.yourKeys", "Your keys"),
                meta: (
                  <span className="flex items-center gap-24">
                    {everyones && owners && <span className="w-140">{t("keys.heading.owner", "Owner")}</span>}
                    {usage.headings}
                    {!tight && <span className="w-140 text-right">{t("keys.heading.expires", "Expires")}</span>}
                  </span>
                ),
                date: common.lastUsed(),
                phone: usage.phoneHeading,
              }}
              ghost={{ meta: 1 }}
              empty={
                owner ? (
                  <Empty
                    icon={icons.search}
                    title={t("keys.noneForFilters", "No keys match these filters")}
                    description={t("keys.noneForFiltersHint", "Remove a filter or clear the search to see more keys.")}
                    actions={
                      <Button size="sm" onClick={clearFilters}>
                        {t("keys.clearFilters", "Clear filters")}
                      </Button>
                    }
                  />
                ) : query.trim() ? (
                  <Empty
                    icon={icons.search}
                    title={t("keys.noneForSearch", "No keys match “{query}”", { query: query.trim() })}
                    description={t("keys.noneForSearchHint", "Search by another name or the start of a key.")}
                    actions={
                      <Button size="sm" onClick={clearFilters}>
                        {t("keys.clearSearch", "Clear search")}
                      </Button>
                    }
                  />
                ) : scope === "archived" && !nothing ? (
                  <Empty
                    icon={icons.key}
                    title={t("keys.noneArchived", "No archived keys")}
                    description={t("keys.noneArchivedHint", "Archived keys stay here, unusable, for the audit trail.")}
                  />
                ) : list.length > 0 ? (
                  <Empty
                    icon={icons.key}
                    title={t("keys.noneActive", "No active keys")}
                    description={t("keys.noneActiveHint", "Disabled and expired keys are under All.")}
                    actions={
                      <Button size="sm" onClick={() => setSearch({ scope: "all" })}>
                        {t("keys.showAll", "Show all keys")}
                      </Button>
                    }
                  />
                ) : (
                  <Empty
                    icon={icons.key}
                    title={t("keys.none", "No keys yet")}
                    description={t("keys.noneHint", "Apps send a key with every request; each key gets its own limits and logs.")}
                    actions={
                      <>
                        {canCreate && (
                          <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setCreating(true)}>
                            {t("keys.create", "Create key")}
                          </Button>
                        )}
                        {rights.has("keys.own.create") && (
                          <Button size="sm" onClick={() => setConnecting(true)}>
                            {t("keys.connectTools", "Connect a coding tool")}
                          </Button>
                        )}
                        <Link variant="action" href={docsPage("/console/api-keys")} external>
                          {t("keys.readAbout", "Read about keys")}
                        </Link>
                      </>
                    }
                  />
                )
              }
            />
          </Reach>
        )}
      </AppFrame.Body>
      <KeySheet org={org} project={project} keyId={search.key} onClose={() => setSearch({ key: undefined })} />
      <ConnectToolsDialog org={org} project={project} open={connecting} onClose={() => setConnecting(false)} />
      <CreateKeyDialog
        org={org}
        project={project}
        open={creating}
        onClose={() => {
          setCreating(false);
          if (search.create) setSearch({});
        }}
      />
    </>
  );
}
