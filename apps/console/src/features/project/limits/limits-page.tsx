import { useMemo, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AppFrame,
  Badge,
  Button,
  Combobox,
  Empty,
  Link,
  List,
  Menu,
  Meter,
  ProviderPicker,
  Tabs,
  Segmented,
  Select,
  StepDialog,
  Text,
  Toolbar,
  Tooltip,
  icons,
  type ListGroup,
} from "@logicplanes/kaeso-ui";
import { docsPage } from "~/format/docs";
import { limitDescription, limitKindLabel, windowLabel } from "~/format/labels";
import { alertMarks } from "~/format/alert-marks";
import { toast } from "~/shell/toast";
import { api, data } from "~/api/client";
import type { LimitView } from "~/api/generated/types";
import { allKeysQuery } from "~/api/queries/keys";
import { limitsQuery } from "~/api/queries/limits";
import { orgLimitModelsQuery, orgLimitsQuery } from "~/api/queries/org-limits";
import { projectMembersQuery, serviceAccountsQuery } from "~/api/queries/members";
import { catalogueQuery } from "~/api/queries/models";
import { useApiMutation } from "~/auth/mutation";
import { useOrgCurrency } from "~/kaeso/org-money";
import { LimitEditor, draftOf, limitBody, limitProblem, newLimit, sameWindow, type LimitDraft } from "~/kaeso/limit-editor";
import { LimitPreviewLine, useLimitPreview } from "~/kaeso/limit-preview";
import { MoreLimits, addEach, extraDraft, extrasProblem, type ExtraLimit } from "~/kaeso/more-limits";
import {
  EditLimitDialog,
  LimitKindGlyph,
  RemoveLimitDialog,
  limitBlocker,
  useLimitText,
  useParentLimits,
  type LimitOwner,
  type LimitTarget,
} from "~/kaeso/limits-section";
import { usePageCreateAction } from "~/shell/create-action";
import { ProjectHeader } from "~/shell/project-header";
import { AgentProtectionDialog } from "./agent-protection";
import { serviceAccountName, usePartyName } from "../keys/party";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights } from "~/auth/session";
import { orgLimitCells } from "~/features/org/limits-page";
import { locale, t, type Locale } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";
import { LoadFailed } from "~/features/org/load-failed";
import { common } from "~/i18n/common";
import { Share, lastDays } from "~/kaeso/share";
import { LimitFigure } from "~/kaeso/limit-figure";
import { ProjectScopeChips, namedModels, sameScope, scopeModels, useScopeNames } from "~/kaeso/limit-scope";
import { providerOptions, useOrgProviderKeys, useProviders } from "~/kaeso/providers";

type Level = "project" | "member" | "key";
export type LimitsSearch = { level?: Level; sort?: "used"; add?: boolean; provider?: string };

type Use = Pick<LimitView, "amount" | "used">;

// How full a limit is, or null when its use isn't known.
const share = (l: Use): number | null => {
  const amount = Number(l.amount);
  return l.used == null || !(amount > 0) ? null : Number(l.used) / amount;
};

const byUse = (a: Use, b: Use): number => {
  const x = share(a);
  const y = share(b);
  return x === y ? 0 : x === null ? 1 : y === null ? -1 : y - x;
};

// The member, service account or key a limit applies to, as the add dialog's picker names it.
const subjectValue = (l: LimitView): string =>
  l.subject.type === "user" ? `user:${l.subject.id}` : l.subject.type === "service_account" ? `sa:${l.subject.id}` : l.subject.id;

const LEVEL_IDS: Level[] = ["project", "member", "key"];

const levels = (): { value: Level; label: string; title: string; none: string; empty: string }[] => [
  {
    value: "project",
    label: common.project(),
    title: common.project(),
    none: t("limits.noneProject", "No project limits yet"),
    empty: t("limits.emptyProject", "Add a spend budget or a rate limit for the whole project."),
  },
  {
    value: "member",
    label: common.members(),
    title: t("limits.membersAndAccounts", "Members and service accounts"),
    none: t("limits.noneMember", "No member limits yet"),
    empty: t("limits.emptyMember", "Add a spend budget or a rate limit for a member or a service account."),
  },
  {
    value: "key",
    label: t("limits.keys", "Keys"),
    title: t("limits.keys", "Keys"),
    none: t("limits.noneKey", "No key limits yet"),
    empty: t("limits.emptyKey", "Add a spend budget or a rate limit for one key."),
  },
];

export function LimitsPage({ org, project, search }: { org: string; project: string; search: LimitsSearch }) {
  const navigate = useNavigate();
  const rights = useProjectRights(org, project);
  const limits = useQuery(limitsQuery(org, project));
  // The gateway knows each named model's provider, which the catalogue may not show to everyone.
  const forProvider = useQuery({ ...limitsQuery(org, project, { provider: search.provider ?? "" }), enabled: !!search.provider });
  const orgLimits = useQuery({
    ...orgLimitsQuery(org, { project, ...(search.provider ? { provider: search.provider } : {}) }),
    enabled: useOrgRights(org).has("org.limits.view") && !search.level,
  });
  // The organization's limits name models as `provider/model`; its list of them carries their names.
  const orgModels = useQuery({ ...orgLimitModelsQuery(org), enabled: !!orgLimits.data?.some((x) => x.models.length > 0) });
  const named = useMemo(() => namedModels(orgModels.data ?? []), [orgModels.data]);
  const subjectName = useSubjectName(org, project);
  const archivedKey = useArchivedKey(org, project);
  const [adding, setAdding] = useState(!!search.add);
  const [protecting, setProtecting] = useState(false);
  const [editing, setEditing] = useState<LimitView>();
  const [removing, setRemoving] = useState<LimitView | null>(null);
  const [removeOpen, setRemoveOpen] = useState(false);
  const [copying, setCopying] = useState<LimitView>();
  const canManage = rights.has("limits.manage");
  const protectionButton = (
    <Button size="sm" leadingIcon={icons.agent} onClick={() => setProtecting(true)}>
      {t("limits.protection.title", "Agent protection")}
    </Button>
  );
  usePageCreateAction(canManage ? { label: t("limits.add", "Add limit"), run: () => setAdding(true) } : null);

  const go = (next: { level?: Level | undefined; sort?: "used" | undefined; provider?: string | undefined }) =>
    void navigate({
      to: "/orgs/$org/projects/$project/limits",
      params: { org, project },
      search: {
        ...(next.level ? { level: next.level } : {}),
        ...(next.sort ? { sort: next.sort } : {}),
        ...(next.provider ? { provider: next.provider } : {}),
      },
      replace: true,
    });
  const setLevel = (level: Level | undefined) => go({ level, sort: search.sort, provider: search.provider });
  const { models: catalogue } = useScopeNames(org, project);
  const providers = useProviders(org);
  const { keys } = useOrgProviderKeys(org);

  const all = useMemo(() => limits.data ?? [], [limits.data]);
  const scoped = useMemo(() => {
    // Beside the catalogue's, the providers the organization has keys for or added, so a limit on
    // a model the person can't see still filters.
    const ids = new Set(catalogue.map((m) => m.provider));
    for (const k of keys) ids.add(k.provider);
    for (const p of providers.list) if (p.custom) ids.add(p.id);
    for (const l of all) for (const p of l.providers) ids.add(p);
    if (search.provider) ids.add(search.provider);
    return providerOptions(providers, keys, [...ids]);
  }, [catalogue, all, providers, keys, search.provider]);
  const counted = new Set((forProvider.data ?? []).map((x) => x.id));
  const byProvider = (x: LimitView) => !search.provider || counted.has(x.id);
  const levelList = levels();
  const level = levelList.find((l) => l.value === search.level);
  const groups: ListGroup[] = levelList
    .filter((l) => !level || l === level)
    .map((l) => {
      const list = all
        .filter((x) => x.level === l.value && byProvider(x))
        .sort((a, b) => (search.sort === "used" ? byUse(a, b) : 0) || Number(archivedKey(a)) - Number(archivedKey(b)));
      return {
        id: l.value,
        title: l.title,
        count: list.length,
        items: list.map((x) => ({
          id: x.id,
          textValue: subjectName(x) ?? limitKindLabel(x.kind, x.measure),
          glyph: <LimitGlyph org={org} project={project} limit={x} />,
          title: <LimitTitle org={org} project={project} limit={x} subject={subjectName(x)} archivedKey={archivedKey(x)} />,
          subtitle: <LimitSubtitle org={org} project={project} limit={x} subject={subjectName(x)} />,
          meta: <LimitUse org={org} project={project} limit={x} />,
          date: <LimitResets org={org} project={project} limit={x} />,
          actions: canManage ? (
            <Menu>
              <Menu.Trigger>
                <Button
                  variant="ghost"
                  icon={icons.more}
                  aria-label={t("limits.rowActions", "Actions for the {limit}", { limit: limitDescription(x) })}
                  size="xs"
                />
              </Menu.Trigger>
              <Menu.Content align="end">
                <Menu.Item icon={icons.edit} onClick={() => setEditing(x)}>
                  {common.edit()}
                </Menu.Item>
                {x.level !== "project" && (
                  <Menu.Item icon={icons.copy} onClick={() => setCopying(x)}>
                    {t("limits.copyTo", "Copy to…")}
                  </Menu.Item>
                )}
                <Menu.Item icon={icons.delete} variant="danger" onClick={() => remove(x)}>
                  {common.remove()}
                </Menu.Item>
              </Menu.Content>
            </Menu>
          ) : undefined,
        })),
      };
    })
    .filter((g) => g.items.length > 0);
  // The organization's limits that count the project come first: every limit here stays within them.
  const above = orgLimits.data ?? [];
  if (!level && above.length > 0) {
    groups.unshift({
      id: "org",
      title: t("limits.orgGroup", "Organization"),
      count: above.length,
      items: (search.sort === "used" ? [...above].sort(byUse) : above).map((x) => ({
        id: x.id,
        textValue: limitDescription(x),
        ...orgLimitCells(x, { org, models: named, providerName: (id) => providers.name(id) }),
        actions: (
          <Button
            variant="ghost"
            size="xs"
            icon={icons.settings}
            href={`/settings/orgs/${org}/limits`}
            aria-label={t("limits.orgManage", "Change the {limit} in the organization's settings", { limit: limitDescription(x) })}
          />
        ),
      })),
    });
  }
  const bare = limits.isSuccess && groups.length === 0 && !level && !search.provider;
  const remove = (x: LimitView) => {
    setRemoving(x);
    setRemoveOpen(true);
  };

  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("limits.title", "Limits")}
        path="limits"
        tabs={
          <Tabs variant="pill" value={search.level ?? "all"} onValueChange={(v) => setLevel(v === "all" ? undefined : (v as Level))}>
            <Tabs.List aria-label={t("limits.level", "Level")}>
              <Tabs.Tab value="all">{common.all()}</Tabs.Tab>
              {levelList.map((l) => (
                <Tabs.Tab key={l.value} value={l.value}>
                  {l.label}
                </Tabs.Tab>
              ))}
            </Tabs.List>
          </Tabs>
        }
        actions={
          <span className="flex items-center gap-8">
            <Share org={org} target={{ kind: "budget", project, ...lastDays(1), costs: rights.has("costs.view") }} />
            {/* The header keeps two buttons, so a phone fits them beside the title: with limits, agent protection waits in the toolbar. */}
            {bare && protectionButton}
            {!bare &&
              (canManage ? (
                <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setAdding(true)}>
                  {t("limits.add", "Add limit")}
                </Button>
              ) : null)}
          </span>
        }
      />
      {!bare && (
        <Toolbar aria-label={t("limits.filter", "Filter limits")}>
          {scoped.length > 1 && (
            <ProviderPicker
              appearance="select"
              size="sm"
              aria-label={t("limits.provider", "Provider")}
              allLabel={t("limits.allProviders", "All providers")}
              providers={scoped}
              value={search.provider ?? null}
              onValueChange={(p) => go({ level: search.level, sort: search.sort, provider: p ?? undefined })}
            />
          )}
          {protectionButton}
          <Toolbar.Spacer />
          <Select
            aria-label={t("limits.sort", "Sort")}
            size="sm"
            icon={icons.sort}
            value={search.sort ?? "level"}
            onValueChange={(v) => go({ level: search.level, sort: v === "used" ? "used" : undefined, provider: search.provider })}
            options={[
              { value: "level", label: t("limits.sortLevel", "Level") },
              { value: "used", label: t("limits.sortUsed", "Most used") },
            ]}
          />
        </Toolbar>
      )}
      <AppFrame.Body padding="list">
        {limits.isError || forProvider.isError ? (
          <LoadFailed query={limits.isError ? limits : forProvider} title={t("limits.loadFailed", "The limits couldn't load")} size="md" />
        ) : (
          <List
            aria-label={t("limits.title", "Limits")}
            groups={groups}
            loading={limits.isPending || (!!search.provider && forProvider.isPending)}
            {...(canManage ? { onOpen: (item: { id: string }) => setEditing(all.find((x) => x.id === item.id)) } : {})}
            ghost={{ subtitle: false, meta: 1 }}
            empty={
              search.provider ? (
                <Empty
                  title={t("limits.noneForProvider", "No limits count {provider}", { provider: providers.name(search.provider) })}
                  description={t("limits.noneForProviderHint", "A limit counts a provider when it names the provider or one of its models.")}
                  actions={<Button onClick={() => go({ level: search.level, sort: search.sort })}>{t("limits.clearFilters", "Clear filters")}</Button>}
                />
              ) : level ? (
                <Empty title={level.none} description={level.empty} />
              ) : (
                <Empty
                  title={t("limits.none", "No limits yet")}
                  description={t("limits.emptyAll", "Spend budgets and rate limits; a request must pass every one that applies.")}
                  actions={
                    <>
                      {canManage && (
                        <Button variant="primary" leadingIcon={icons.add} onClick={() => setAdding(true)}>
                          {t("limits.add", "Add limit")}
                        </Button>
                      )}
                      <Link variant="action" href={docsPage("/console/limits-and-budgets")} external>
                        {t("limits.readAbout", "Read about limits")}
                      </Link>
                    </>
                  }
                />
              )
            }
          />
        )}
      </AppFrame.Body>
      {editing && (
        <EditLimitDialog
          org={org}
          project={project}
          limit={editing}
          onClose={() => setEditing(undefined)}
          onRemove={() => {
            setEditing(undefined);
            remove(editing);
          }}
        />
      )}
      {removing && <RemoveLimitDialog org={org} project={project} limit={removing} open={removeOpen} onOpenChange={setRemoveOpen} />}
      {adding && <AddLimitDialog org={org} project={project} initialLevel={search.level ?? "project"} onClose={() => setAdding(false)} />}
      {protecting && <AgentProtectionDialog org={org} project={project} canManage={canManage} onClose={() => setProtecting(false)} />}
      {copying && (
        <AddLimitDialog
          org={org}
          project={project}
          initialLevel={copying.level as Level}
          copy={{
            draft: draftOf(copying),
            // The gateway allows one limit of a kind, scope and period per subject.
            taken: new Set(all.filter((x) => x.level === copying.level && sameWindow(x, draftOf(copying)) && sameScope(x, copying)).map(subjectValue)),
          }}
          onClose={() => setCopying(undefined)}
        />
      )}
    </>
  );
}

// Floors, not widths: the meters line up across rows, and a longer text pushes its meter over instead of running into it.
// Until the page is wide, a German row leaves that room to its name.
const RESETS_WIDTH: Record<Locale, string> = { en: "md:min-w-120", de: "md:min-w-120 xl:min-w-180", "zh-CN": "md:min-w-120" };

function LimitGlyph({ org, project, limit }: { org: string; project: string; limit: LimitView }) {
  return <LimitKindGlyph kind={useLimitText(org, project, limit).kind} />;
}

function LimitTitle({
  org,
  project,
  limit,
  subject,
  archivedKey,
}: {
  org: string;
  project: string;
  limit: LimitView;
  subject: string | undefined;
  archivedKey: boolean;
}) {
  return (
    <span className="flex min-w-0 items-center gap-8">
      <Text truncate tone="inherit">
        {subject ?? limitKindLabel(limit.kind, limit.measure)}
      </Text>
      <Tooltip
        content={limit.hard ? t("limits.hardHint", "Refuses requests once it is used up.") : t("limits.softHint", "Alerts only; requests continue past it.")}
      >
        <Badge tone={limit.hard ? "neutral" : "outline"} tabIndex={0} className="shrink-0">
          {limit.hard ? t("limits.hard", "Hard") : t("limits.soft", "Soft")}
        </Badge>
      </Tooltip>
      <span className="hidden min-w-0 shrink-1000 sm:flex">
        <ProjectScopeChips org={org} project={project} scope={limit} />
      </span>
      {archivedKey && (
        <Tooltip content={t("limits.keyArchivedHint", "The key is archived, so this limit no longer applies to any request.")}>
          <Badge tone="outline">{t("limits.keyArchived", "Key archived")}</Badge>
        </Tooltip>
      )}
    </span>
  );
}

function LimitSubtitle({ org, project, limit, subject }: { org: string; project: string; limit: LimitView; subject: string | undefined }) {
  const text = useLimitText(org, project, limit);
  return (
    <span className="flex min-w-0 items-center gap-8">
      <span className="min-w-0 truncate">
        {[
          ...(subject ? [limitKindLabel(limit.kind, limit.measure)] : []),
          windowLabel(limit),
          ...(limit.models.length + limit.providers.length === 0 ? [text.scope] : []),
          ...(text.observed ? [t("limits.observedShort", "{amount} reported by sources", { amount: text.observed })] : []),
        ].join(" · ")}
      </span>
      <span className="flex min-w-0 sm:hidden">
        <ProjectScopeChips org={org} project={project} scope={limit} compact />
      </span>
    </span>
  );
}

function LimitUse({ org, project, limit }: { org: string; project: string; limit: LimitView }) {
  const text = useLimitText(org, project, limit);
  const amount = Number(limit.amount);
  return (
    <span className="flex items-center gap-12">
      <Text variant="small" tone="secondary" tabular className="md:text-right md:whitespace-nowrap">
        <LimitFigure figure={text.value} />
      </Text>
      {limit.period !== "session" && (
        <Meter
          className="w-64 xl:w-120"
          value={amount > 0 ? Number(limit.used ?? 0) / amount : 0}
          thresholds={alertMarks(limit)}
          aria-label={t("limits.use", "{kind} use", { kind: limitKindLabel(limit.kind, limit.measure) })}
        />
      )}
    </span>
  );
}

function LimitResets({ org, project, limit }: { org: string; project: string; limit: LimitView }) {
  const text = useLimitText(org, project, limit);
  return (
    <span className={`flex justify-end ${RESETS_WIDTH[locale()]}`}>{limit.period === "minute" ? t("limits.lastMinute", "Last minute") : text.resets}</span>
  );
}

function useArchivedKey(org: string, project: string) {
  const rights = useProjectRights(org, project);
  const keys = useQuery({ ...allKeysQuery(org, project, { include_archived: true }), enabled: rights.has("keys.all.view") });
  const archived = new Set((keys.data ?? []).filter((k) => k.state === "archived").map((k) => k.id));
  return (l: LimitView) => l.subject.type === "key" && archived.has(l.subject.id);
}

function useSubjectName(org: string, project: string) {
  const rights = useProjectRights(org, project);
  const keys = useQuery({ ...allKeysQuery(org, project, { include_archived: true }), enabled: rights.has("keys.all.view") });
  const partyName = usePartyName(org, project);
  return (l: LimitView): string | undefined => {
    const { type, id } = l.subject;
    if (type === "project") return undefined;
    if (type === "user") return partyName({ kind: "user", id });
    if (type === "service_account") return serviceAccountName(partyName({ kind: "service_account", id }));
    return keys.data?.find((k) => k.id === id)?.name ?? id;
  };
}

function AddLimitDialog({
  org,
  project,
  initialLevel,
  copy,
  onClose,
}: {
  org: string;
  project: string;
  initialLevel: Level;
  /** Making an existing limit for someone else: its settings, and the subjects that have one like it. */
  copy?: { draft: LimitDraft; taken: ReadonlySet<string> } | undefined;
  onClose: () => void;
}) {
  const rights = useProjectRights(org, project);
  const members = useQuery({ ...projectMembersQuery(org, project), enabled: rights.has("project.members.view") });
  const accounts = useQuery({ ...serviceAccountsQuery(org, project), enabled: rights.has("service_accounts.view") });
  const keys = useQuery({ ...allKeysQuery(org, project), enabled: rights.has("keys.all.view") });
  const catalogue = useQuery(catalogueQuery(org, project));
  const [level, setLevel] = useState<Level>(initialLevel);
  const [subject, setSubject] = useState<string | null>(null);
  const [draft, setDraft] = useState<LimitDraft>(copy?.draft ?? newLimit());
  const [more, setMore] = useState<ExtraLimit[]>([]);
  const unsaved = useEdited([level, subject, draft, more]);
  const free = (o: { value: string }) => !copy?.taken.has(o.value);

  const memberOptions = [
    ...(members.data ?? []).map((m) => ({ value: `user:${m.user.id}`, label: m.user.name, description: m.user.email ?? undefined })),
    ...(accounts.data ?? []).map((a) => ({ value: `sa:${a.id}`, label: a.name, description: t("limits.serviceAccount", "Service account") })),
  ].filter(free);
  const keyOptions = (keys.data ?? [])
    .filter((k) => k.state !== "archived")
    .map((k) => ({ value: k.id, label: k.name, description: k.redacted }))
    .filter(free);

  const target: LimitTarget | null =
    level === "project"
      ? { level: "project" }
      : !subject
        ? null
        : level === "member"
          ? subject.startsWith("sa:")
            ? { level: "member", service_account: subject.slice(3) }
            : { level: "member", user: subject.slice(5) }
          : { level: "key", key: subject };
  const key = level === "key" ? keys.data?.find((k) => k.id === subject) : undefined;
  const owner: LimitOwner | undefined = key
    ? { kind: key.principal.kind === "service_account" ? "service_account" : "user", id: key.principal.id ?? "" }
    : undefined;
  const parents = useParentLimits(org, project, { level }, owner);
  const currency = useOrgCurrency(org);
  const models = scopeModels(catalogue.data ?? []);
  const extras = draft.kind === "tool_call_rate" ? [] : more;
  const blocker =
    limitBlocker(draft, parents, currency, models) ??
    extrasProblem(draft, extras, currency) ??
    extras.map((e) => limitBlocker(extraDraft(draft, e), parents, currency, models)).find(Boolean) ??
    null;
  const preview = useLimitPreview(org, project, target && !limitProblem(draft, currency) ? { ...target, ...limitBody(draft) } : null);

  const queryClient = useQueryClient();
  const listed = ["orgs", org, "projects", project, "limits"];
  const add = useApiMutation({
    mutationFn: async (to: LimitTarget) =>
      addEach(
        draft,
        extras,
        async (d) =>
          data(await api.POST("/platform/v1/orgs/{org}/projects/{project}/limits", { params: { path: { org, project } }, body: { ...to, ...limitBody(d) } })),
        (left, rest) => {
          setDraft(left);
          setMore(rest);
          void queryClient.invalidateQueries({ queryKey: listed });
        },
      ),
    invalidates: [listed],
    onSuccess: ({ first, count }) => {
      toast.success(
        count === 1 ? t("limits.added", "Added the {limit}", { limit: limitDescription(first) }) : t("limits.addedMany", "Added {count} limits", { count }),
      );
      onClose();
    },
  });
  return (
    <StepDialog
      open
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      title={copy ? t("limits.copyTitle", "Copy limit") : t("limits.add", "Add limit")}
      submitLabel={t("limits.add", "Add limit")}
      submitting={add.isPending}
      onSubmit={() => target && !blocker && add.mutate(target)}
      size="md"
      steps={[
        {
          id: "who",
          title: t("limits.whoTitle", "Who does it apply to?"),
          description: t("limits.whoHint", "A request passes its key's, its member's and the project's limits."),
          blockedReason: target
            ? undefined
            : level === "member"
              ? t("limits.chooseMemberOrAccount", "Choose a member or service account")
              : t("limits.chooseKey", "Choose a key"),
          content: (
            <div className="flex flex-col gap-12">
              {!copy && (
                <Segmented
                  aria-label={t("limits.appliesTo", "Applies to")}
                  value={level}
                  onValueChange={(v) => {
                    setLevel(v as Level);
                    setSubject(null);
                  }}
                  options={LEVEL_IDS.map((l) => ({
                    value: l,
                    label: l === "member" ? t("limits.member", "Member") : l === "key" ? t("limits.key", "Key") : common.project(),
                  }))}
                  fullWidth
                />
              )}
              {level !== "project" && (
                <Combobox
                  aria-label={level === "member" ? t("limits.memberOrAccount", "Member or service account") : t("limits.key", "Key")}
                  placeholder={
                    level === "member" ? t("limits.chooseMemberOrAccount", "Choose a member or service account") : t("limits.chooseKey", "Choose a key")
                  }
                  options={level === "member" ? memberOptions : keyOptions}
                  value={subject}
                  onValueChange={(v: string | null) => setSubject(v)}
                />
              )}
            </div>
          ),
        },
        {
          id: "limit",
          title: t("limits.whatTitle", "What's the limit?"),
          description: t("limits.whatHint", "Rates refuse requests above them; budgets refuse or alert once used up."),
          blockedReason: blocker ?? undefined,
          content: (
            <div className="flex flex-col gap-16">
              <LimitEditor
                org={org}
                value={draft}
                onChange={setDraft}
                models={models}
                preview={<LimitPreviewLine preview={preview.data} kind={draft.kind} measure={draft.measure} />}
              />
              {!copy && draft.kind !== "tool_call_rate" && (
                <MoreLimits org={org} first={draft} models={models} currency={currency} value={more} onChange={setMore} />
              )}
            </div>
          ),
        },
      ]}
    />
  );
}
