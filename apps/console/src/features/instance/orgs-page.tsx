import { useMemo, useState } from "react";
import { keepPreviousData, useInfiniteQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  Avatar,
  Button,
  Combobox,
  DataTable,
  Dialog,
  Empty,
  Input,
  Menu,
  Select,
  Status,
  Text,
  Toolbar,
  col,
  icons,
  type SortingState,
} from "@logicplanes/kaeso-ui";
import { formatDate, formatNumber } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { InstanceOrgView } from "~/api/generated/types";
import { instanceOrgsQuery, instanceUsersQuery } from "~/api/queries/instance";
import { useApiMutation } from "~/auth/mutation";
import { useSession } from "~/auth/session";
import { usePageCreateAction } from "~/shell/create-action";
import { toast } from "~/shell/toast";
import { usePhone } from "~/shell/use-phone";
import { InstancePage } from "./instance-page";
import { orgSignIn } from "./sign-in";
import { DeleteNowDialog, useRestoreOrg } from "./org-deletion";
import { t } from "~/i18n";
import { dayWithinYear } from "~/format/short-date";
import { cellWidth, columnWidth } from "~/format/text-width";
import { PhoneFilters, type PhoneFilter } from "~/kaeso/phone-filters";
import { PageFilters, PageSection } from "~/shell/settings-page";
import { useEdited } from "~/kaeso/unsaved";

const STATE_MAX = 208;

const stateTone = (o: InstanceOrgView) => (o.state === "scheduled_for_deletion" ? "danger" : o.owners === 0 ? "warning" : "neutral");

function stateWord(o: InstanceOrgView): string {
  if (o.state === "scheduled_for_deletion")
    return o.deletion_due_at
      ? t("instance.deletionOn", "Deletion on {date}", { date: dayWithinYear(o.deletion_due_at) })
      : t("instance.scheduledForDeletion", "Scheduled for deletion");
  return o.owners === 0 ? t("instance.noOwner", "No owner") : t("common.active", "Active");
}

export type InstanceOrgsSearch = { q?: string; sort?: "deletion"; sso?: "with" | "without"; create?: boolean };

export function InstanceOrgsPage({ search }: { search: InstanceOrgsSearch }) {
  const navigate = useNavigate();
  const [q, setQ] = useState(search.q ?? "");
  const session = useSession();
  const byDeletion = search.sort === "deletion";
  const sorting: SortingState = byDeletion ? [{ id: "state", desc: false }] : [];
  const sso = search.sso === undefined ? undefined : search.sso === "with";
  const orgs = useInfiniteQuery(instanceOrgsQuery(search.q ?? "", byDeletion ? "deletion" : "created", sso));
  const [creating, setCreating] = useState(!!search.create);
  const [deleting, setDeleting] = useState<InstanceOrgView | null>(null);
  const restore = useRestoreOrg();
  usePageCreateAction({ label: t("instance.createOrg", "Create organization"), run: () => setCreating(true) });
  const rows = useMemo(() => orgs.data?.pages.flatMap((p) => p.data) ?? [], [orgs.data]);
  type Shown = { q?: string | undefined; sort?: "deletion" | undefined; sso?: "with" | "without" | undefined };
  const show = (patch: Shown) => {
    const next: Shown = { q: search.q, sort: search.sort, sso: search.sso, ...patch };
    void navigate({
      to: "/settings/instance/orgs",
      search: { ...(next.q ? { q: next.q } : {}), ...(next.sort ? { sort: next.sort } : {}), ...(next.sso ? { sso: next.sso } : {}) },
      replace: true,
    });
  };
  const searchFor = (value: string) => show({ q: value.trim() });
  const sortBy = (next: SortingState) => {
    const state = next.find((s) => s.id === "state");
    const deletion = !!state && !state.desc;
    if (deletion !== byDeletion) show({ sort: deletion ? "deletion" : undefined });
  };

  // The state takes the width of its widest word, so on a phone the names keep the rest of the row; one that needs a look
  // is medium weight, a few percent wider than the regular text the measure assumes.
  const heavy = rows.filter((o) => stateTone(o) !== "neutral").map(stateWord);
  const stateWidth = Math.min(
    STATE_MAX,
    Math.max(
      columnWidth(t("instance.state", "State"), new Set(rows.map(stateWord)), { min: 104, max: STATE_MAX }),
      heavy.length ? cellWidth(new Set(heavy), { min: 0, max: STATE_MAX }) + 8 : 0,
    ),
  );
  const phone = usePhone();
  const columns = useMemo(
    () =>
      phone
        ? phoneColumns()
        : [
            col.custom(
              { id: "name", header: t("common.name", "Name"), size: 192, priority: 1, grow: true },
              (o: InstanceOrgView) => o.name,
              (_v, o) => (
                <span className="flex min-w-0 items-center gap-8">
                  <Avatar name={o.name} {...(o.avatar_url ? { src: o.avatar_url } : {})} kind="org" size={20} decorative />
                  <span className="truncate">{o.name}</span>
                </span>
              ),
            ),
            col.custom(
              { id: "state", header: t("instance.state", "State"), size: stateWidth, priority: 1 },
              (o: InstanceOrgView) => (o.state === "scheduled_for_deletion" ? (o.deletion_due_at ?? "") : "~"),
              (_v, o) => <Status tone={stateTone(o)}>{stateWord(o)}</Status>,
            ),
            col.text({ id: "signIn", header: t("instance.signIn", "Sign-in"), size: 176, priority: 3 }, (o: InstanceOrgView) => orgSignIn(o)),
            col.custom(
              { id: "members", header: t("common.members", "Members"), size: 104, priority: 2 },
              (o: InstanceOrgView) => o.members,
              (v: number) => formatNumber(v),
              { align: "end" },
            ),
            col.custom(
              { id: "projects", header: t("common.projects", "Projects"), size: 104, priority: 2 },
              (o: InstanceOrgView) => o.projects,
              (v: number) => formatNumber(v),
              { align: "end" },
            ),
            col.custom(
              { id: "created", header: t("common.created", "Created"), size: 112, priority: 3 },
              (o: InstanceOrgView) => o.created_at,
              (v: string) => <time dateTime={v}>{formatDate(v)}</time>,
            ),
          ].map((c) => ({ ...c, enableSorting: c.id === "state" })),
    [stateWidth, phone],
  );

  const menus = (
    <>
      <Select
        aria-label={t("instance.orgOrder", "Order")}
        size="sm"
        fullWidth={phone}
        icon={icons.sort}
        value={byDeletion ? "deletion" : "created"}
        onValueChange={(v) => show({ sort: v === "deletion" ? "deletion" : undefined })}
        options={[
          { value: "created", label: t("instance.newestFirst", "Newest first") },
          { value: "deletion", label: t("instance.deletionFirst", "Deletion due first") },
        ]}
      />
      <Select
        aria-label={t("instance.ssoFilter", "Single sign-on")}
        size="sm"
        fullWidth={phone}
        icon={icons.filter}
        value={search.sso ?? "all"}
        onValueChange={(v) => show({ sso: v === "with" || v === "without" ? v : undefined })}
        options={[
          { value: "all", label: t("instance.ssoAll", "All sign-in") },
          { value: "with", label: t("instance.ssoWith", "With single sign-on") },
          { value: "without", label: t("instance.ssoWithout", "Without single sign-on") },
        ]}
      />
    </>
  );
  const filtersSet: PhoneFilter[] = [
    ...(byDeletion ? [{ id: "order", label: t("instance.deletionFirst", "Deletion due first"), onRemove: () => show({ sort: undefined }) }] : []),
    ...(search.sso
      ? [
          {
            id: "sso",
            label: search.sso === "with" ? t("instance.ssoWith", "With single sign-on") : t("instance.ssoWithout", "Without single sign-on"),
            onRemove: () => show({ sso: undefined }),
          },
        ]
      : []),
  ];

  return (
    <InstancePage
      title={t("instance.orgs", "Organizations")}
      actions={
        <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setCreating(true)}>
          {t("instance.createOrg", "Create organization")}
        </Button>
      }
    >
      <PageSection title={t("instance.allOrgs", "All organizations")}>
        <PageFilters>
          <Toolbar.Search
            aria-label={t("instance.searchOrgs", "Search organizations")}
            placeholder={t("common.name", "Name")}
            value={q}
            onValueChange={setQ}
            onClear={() => searchFor("")}
            onKeyDown={(e) => e.key === "Enter" && searchFor(q)}
            onBlur={() => q.trim() !== (search.q ?? "") && searchFor(q)}
          />
          {phone ? <PhoneFilters set={filtersSet}>{menus}</PhoneFilters> : menus}
        </PageFilters>
        <DataTable
          aria-label={t("instance.orgs", "Organizations")}
          data={rows}
          columns={columns}
          listOnPhone
          density={phone ? "comfortable" : "default"}
          getRowId={(o) => o.id}
          loading={orgs.isPending}
          error={orgs.isError && rows.length === 0 ? t("instance.orgsFailed", "Organizations couldn't load") : undefined}
          onRetry={() => void orgs.refetch()}
          empty={
            search.q || search.sso ? (
              <Empty
                size="card"
                icon={icons.search}
                title={t("instance.noOrgsMatch", "No organizations match these filters")}
                description={t("instance.noOrgsMatchHint", "Search by another name or show every kind of sign-in.")}
                actions={
                  <Button
                    size="sm"
                    onClick={() => {
                      setQ("");
                      show({ q: undefined, sso: undefined });
                    }}
                  >
                    {t("instance.clearFilters", "Clear filters")}
                  </Button>
                }
              />
            ) : (
              <Empty size="card" icon={icons.organization} title={t("instance.noOrgs", "No organizations")} />
            )
          }
          hasMore={orgs.hasNextPage}
          loadingMore={orgs.isFetchingNextPage}
          onLoadMore={() => void orgs.fetchNextPage()}
          onRowClick={(o) => void navigate({ to: "/settings/instance/orgs/$instanceOrg", params: { instanceOrg: o.id } })}
          sorting={sorting}
          onSortingChange={sortBy}
          rowMenu={(o) =>
            o.state === "scheduled_for_deletion" ? (
              <>
                <Menu.Item icon={icons.undo} onClick={() => restore.mutate(o.id)}>
                  {t("instance.restoreOrg", "Restore organization")}
                </Menu.Item>
                {session.org_deletion.allowed && (
                  <Menu.Item icon={icons.delete} variant="danger" onClick={() => setDeleting(o)}>
                    {t("instance.deleteNow", "Delete now")}
                  </Menu.Item>
                )}
              </>
            ) : undefined
          }
        />
      </PageSection>
      {creating && (
        <CreateOrgDialog
          onClose={() => {
            setCreating(false);
            if (search.create) show({ q: search.q, sort: search.sort });
          }}
        />
      )}
      {deleting && <DeleteNowDialog org={deleting} onClose={() => setDeleting(null)} inTable />}
    </InstancePage>
  );
}

/** A phone's row: the organization over what its sign-in requires, else its projects; at its end what is not as usual over its members. */
function phoneColumns() {
  return [
    col.custom(
      { id: "name", header: t("common.name", "Name"), size: 192, priority: 1, grow: true },
      (o: InstanceOrgView) => o.name,
      (_v, o) => (
        <span className="flex w-full min-w-0 items-center gap-12">
          <Avatar name={o.name} {...(o.avatar_url ? { src: o.avatar_url } : {})} kind="org" size={32} decorative />
          <span className="flex min-w-0 flex-1 flex-col gap-2">
            <Text weight="medium" truncate>
              {o.name}
            </Text>
            <Text variant="small" tone="secondary" truncate>
              {o.require_sso || o.require_2fa
                ? orgSignIn(o)
                : t("instance.projectCount", "{count, plural, =0 {No projects} one {# project} other {# projects}}", { count: o.projects })}
            </Text>
          </span>
        </span>
      ),
    ),
    col.custom(
      { id: "state", header: t("instance.state", "State"), size: 144, priority: 1 },
      (o: InstanceOrgView) => o.state,
      (_v, o) => (
        <span className="flex min-w-0 flex-col items-end gap-2">
          {stateTone(o) !== "neutral" && <Status tone={stateTone(o)}>{stateWord(o)}</Status>}
          <Text variant="small" tone="secondary" tabular>
            {t("instance.memberCount", "{count, plural, one {# member} other {# members}}", { count: o.members })}
          </Text>
        </span>
      ),
      { align: "end" as const },
    ),
  ].map((c) => ({ ...c, enableSorting: false }));
}

function CreateOrgDialog({ onClose }: { onClose: () => void }) {
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const [owner, setOwner] = useState<string | null>(null);
  const unsaved = useEdited([name, owner]);
  const [query, setQuery] = useState("");
  const users = useInfiniteQuery({ ...instanceUsersQuery(query, "active"), placeholderData: keepPreviousData });
  const options = (users.data?.pages.flatMap((p) => p.data) ?? []).map((u) => ({
    value: u.id,
    label: u.name,
    description: u.email ?? undefined,
    leading: <Avatar name={u.name} {...(u.avatar_url ? { src: u.avatar_url } : {})} size={20} decorative />,
  }));
  const create = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/instance/orgs", { body: { name: name.trim(), ...(owner ? { owner } : {}) } })),
    invalidates: [["instance", "orgs"], ["session"], ["me", "memberships"]],
    onSuccess: (o) => {
      toast.success(t("instance.orgCreated", "{name} created", { name: o.name }));
      onClose();
      void navigate({ to: "/settings/instance/orgs/$instanceOrg", params: { instanceOrg: o.id } });
    },
  });
  const reason = name.trim() ? undefined : t("instance.orgNameNeeded", "Give the organization a name");
  return (
    <Dialog
      busy={create.isPending}
      open
      unsaved={unsaved}
      onOpenChange={(o) => !o && onClose()}
      size="sm"
      title={t("instance.createOrg", "Create organization")}
      onSubmit={() => create.mutate()}
      submitLabel={t("instance.createOrg", "Create organization")}
      blockedReason={reason}
    >
      <div className="flex flex-col gap-16">
        <Input label={t("common.name", "Name")} value={name} onChange={(e) => setName(e.target.value)} maxLength={100} autoFocus />
        <Combobox
          label={t("instance.owner", "Owner")}
          optional
          description={t("instance.createOrgHint", "Leave it empty to own it yourself; with someone else you aren't a member.")}
          placeholder={t("instance.searchUsers", "Search users")}
          options={options}
          loading={users.isFetching}
          onInputValueChange={setQuery}
          searchDelay={250}
          value={owner}
          onValueChange={(v: string | null) => setOwner(v)}
          emptyText={t("instance.noUsersMatch", "No users match")}
        />
      </div>
    </Dialog>
  );
}
