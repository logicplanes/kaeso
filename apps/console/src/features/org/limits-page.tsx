import { useMemo, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertDialog,
  Badge,
  Button,
  Combobox,
  Dialog,
  DialogScope,
  Empty,
  List,
  Menu,
  Meter,
  Select,
  Switch,
  Text,
  Tooltip,
  icons,
} from "@logicplanes/kaeso-ui";
import { api, data, ifMatch } from "~/api/client";
import type { GroupView, OrgLimitView, ProjectView } from "~/api/generated/types";
import { groupsQuery } from "~/api/queries/groups";
import { orgLimitModelsQuery, orgLimitsQuery } from "~/api/queries/org-limits";
import { orgProjectsQuery } from "~/api/queries/projects";
import { useApiMutation } from "~/auth/mutation";
import { useOrgRights } from "~/auth/session";
import { alertMarks } from "~/format/alert-marks";
import { limitDescription, limitKindLabel, windowLabel } from "~/format/labels";
import { locale, t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";
import { common } from "~/i18n/common";
import { LimitEditor, draftOf, limitBody, limitProblem, newLimit, sameWindow, type LimitDraft } from "~/kaeso/limit-editor";
import { LimitPreviewLine, useLimitPreview } from "~/kaeso/limit-preview";
import { MoreLimits, addEach, extrasProblem, type ExtraLimit } from "~/kaeso/more-limits";
import { LimitFigure } from "~/kaeso/limit-figure";
import { ScopeChips, namedModels, sameScope, type ScopeModel } from "~/kaeso/limit-scope";
import { LimitKindGlyph, limitText } from "~/kaeso/limits-section";
import { useOrgCurrency } from "~/kaeso/org-money";
import { useProviders } from "~/kaeso/providers";
import { usePageCreateAction } from "~/shell/create-action";
import { toast } from "~/shell/toast";
import { LoadFailed } from "./load-failed";
import { OrgPage } from "./org-page";

const LIMITS_KEY = (org: string) => ["orgs", org, "limits"] as const;

/** What an organization's limit counts, as a list of its projects or every project. */
export function projectsWords(ids: readonly string[], projects: readonly ProjectView[]): string {
  if (ids.length === 0) return t("org.limits.allProjects", "All projects");
  const names = ids.map((id) => projects.find((p) => p.id === id)?.name ?? id);
  return new Intl.ListFormat(locale(), { type: "conjunction" }).format(names);
}

/** Whom an organization's limit counts, when it is a group's: the group, together or each member. */
export function groupWords(l: Pick<OrgLimitView, "group" | "each_member">, groups: readonly GroupView[]): string | undefined {
  if (!l.group) return undefined;
  const name = groups.find((g) => g.id === l.group)?.name ?? l.group;
  return l.each_member ? t("org.limits.groupEach", "Each member of {group}", { group: name }) : t("org.limits.groupTogether", "Group {group}", { group: name });
}

/** How a row shows one of the organization's limits: what it limits and counts, its use and when it resets. */
export function orgLimitCells(
  l: OrgLimitView,
  { org, models, providerName, where }: { org: string; models: readonly ScopeModel[]; providerName: (id: string) => string; where?: string | undefined },
) {
  const text = limitText(l, models, providerName);
  const amount = Number(l.amount);
  return {
    glyph: <LimitKindGlyph kind={text.kind} />,
    title: (
      <span className="flex min-w-0 items-center gap-8">
        <Text truncate tone="inherit">
          {limitKindLabel(l.kind, l.measure)}
        </Text>
        <Tooltip
          content={l.hard ? t("limits.hardHint", "Refuses requests once it is used up.") : t("limits.softHint", "Alerts only; requests continue past it.")}
        >
          <Badge tone={l.hard ? "neutral" : "outline"} tabIndex={0} className="shrink-0">
            {l.hard ? t("limits.hard", "Hard") : t("limits.soft", "Soft")}
          </Badge>
        </Tooltip>
        <span className="hidden min-w-0 shrink-1000 sm:flex">
          <ScopeChips org={org} models={models} scope={l} />
        </span>
      </span>
    ),
    subtitle: (
      <span className="flex min-w-0 items-center gap-8">
        <span className="min-w-0 truncate">
          {[
            windowLabel(l),
            ...(where ? [where] : []),
            ...(l.models.length + l.providers.length === 0 ? [text.scope] : []),
            ...(text.observed ? [t("limits.observedShort", "{amount} reported by sources", { amount: text.observed })] : []),
          ].join(" · ")}
        </span>
        <span className="flex min-w-0 sm:hidden">
          <ScopeChips org={org} models={models} scope={l} compact />
        </span>
      </span>
    ),
    meta: (
      <span className="flex items-center gap-12">
        <Text variant="small" tone="secondary" tabular className="md:text-right md:whitespace-nowrap">
          <LimitFigure figure={text.value} />
        </Text>
        {l.period !== "session" && (
          <Meter
            className="w-64 xl:w-120"
            value={amount > 0 ? Number(l.used ?? 0) / amount : 0}
            thresholds={alertMarks(l)}
            aria-label={t("limits.use", "{kind} use", { kind: limitKindLabel(l.kind, l.measure) })}
          />
        )}
      </span>
    ),
    date: (
      <Text variant="small" tone="secondary">
        {l.period === "minute" ? t("limits.lastMinute", "Last minute") : text.resets}
      </Text>
    ),
  };
}

export function OrgLimitsPage({ org }: { org: string }) {
  const rights = useOrgRights(org);
  const canView = rights.has("org.limits.view");
  const canManage = rights.has("org.limits.manage");
  const limits = useQuery({ ...orgLimitsQuery(org), enabled: canView });
  const offered = useQuery({ ...orgLimitModelsQuery(org), enabled: canView });
  const projects = useQuery({ ...orgProjectsQuery(org, true), enabled: canView });
  const groups = useQuery({ ...groupsQuery(org), enabled: canView && rights.has("members.view") });
  const providers = useProviders(org);
  const models = useMemo(() => namedModels(offered.data ?? []), [offered.data]);
  // The limit the dialog edits, or none when it adds one.
  const [editing, setEditing] = useState<OrgLimitView>();
  const [dialogOpen, setDialogOpen] = useState(false);
  const open = (l?: OrgLimitView) => {
    setEditing(l);
    setDialogOpen(true);
  };
  const [deleting, setDeleting] = useState<OrgLimitView | null>(null);
  const [deleteOpen, setDeleteOpen] = useState(false);
  usePageCreateAction(canView && canManage ? { label: t("org.limits.add", "Add limit"), run: () => open() } : null);
  const providerName = (id: string) => providers.name(id);
  const list = limits.data ?? [];
  const projectList = projects.data ?? [];

  const items = list.map((l) => ({
    id: l.id,
    textValue: limitDescription(l),
    ...orgLimitCells(l, {
      org,
      models,
      providerName,
      where: [groupWords(l, groups.data ?? []), projectsWords(l.projects, projectList)].filter(Boolean).join(" · "),
    }),
    ...(canManage && {
      actions: (
        <Menu>
          <Menu.Trigger>
            <Button
              variant="ghost"
              icon={icons.more}
              aria-label={t("org.limits.actions", "Actions for the {limit}", { limit: limitDescription(l) })}
              size="xs"
            />
          </Menu.Trigger>
          <Menu.Content align="end">
            {canManage && (
              <Menu.Item icon={icons.edit} onClick={() => open(l)}>
                {common.edit()}
              </Menu.Item>
            )}
            {canManage && (
              <Menu.Item
                icon={icons.delete}
                variant="danger"
                onClick={() => {
                  setDeleting(l);
                  setDeleteOpen(true);
                }}
              >
                {common.delete()}
              </Menu.Item>
            )}
          </Menu.Content>
        </Menu>
      ),
    }),
  }));

  return (
    <OrgPage
      org={org}
      title={t("org.limits.title", "Limits")}
      hidden={t("org.limits.hidden", "You can't see the organization's limits here")}
      right="org.limits.view"
      description={t("org.limits.description", "Limits and budgets across all projects, or the ones you choose.")}
      actions={
        canManage ? (
          <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => open()}>
            {t("org.limits.add", "Add limit")}
          </Button>
        ) : null
      }
    >
      <List
        aria-label={t("org.limits.title", "Limits")}
        items={items}
        loading={limits.isPending}
        ghost={!limits.isError && { subtitle: false, meta: 1 }}
        empty={
          limits.isError ? (
            <LoadFailed query={limits} title={t("org.limits.loadFailed", "The organization's limits couldn't load")} size="md" />
          ) : (
            <Empty
              title={t("org.limits.none", "No organization limits yet")}
              description={t("org.limits.noneHint", "Add one to cap what every project spends together, such as $200 a month on Anthropic.")}
            />
          )
        }
      />
      <DialogScope open={dialogOpen}>
        <OrgLimitDialog
          org={org}
          models={models}
          projects={projectList}
          groups={groups.data}
          taken={list.filter((l) => l.id !== editing?.id)}
          limit={editing}
          open={dialogOpen}
          onOpenChange={setDialogOpen}
        />
      </DialogScope>
      {deleting && (
        <DialogScope open={deleteOpen}>
          <DeleteOrgLimitDialog org={org} limit={deleting} open={deleteOpen} onOpenChange={setDeleteOpen} />
        </DialogScope>
      )}
    </OrgPage>
  );
}

function OrgLimitDialog({
  org,
  models,
  projects,
  groups,
  taken,
  limit,
  open,
  onOpenChange,
}: {
  org: string;
  models: readonly ScopeModel[];
  projects: readonly ProjectView[];
  /** The organization's groups, for a group's limit; none for someone who can't see them. */
  groups: readonly GroupView[] | undefined;
  /** The organization's other limits, one of which the new one mustn't repeat. */
  taken: readonly OrgLimitView[];
  limit?: OrgLimitView | undefined;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const currency = useOrgCurrency(org);
  const [draft, setDraft] = useState<LimitDraft>(() => (limit ? draftOf(limit) : newLimit()));
  const [chosen, setChosen] = useState<string[]>(() => (limit ? [...limit.projects] : []));
  const [group, setGroup] = useState<string | null>(() => limit?.group ?? null);
  const [each, setEach] = useState(() => limit?.each_member ?? false);
  const whom = group ? { group, each_member: each } : {};
  const firstGroup = groups?.[0];
  const [more, setMore] = useState<ExtraLimit[]>([]);
  const unsaved = useEdited([draft, chosen, group, each, more]);
  const queryClient = useQueryClient();
  const extras = limit || draft.kind === "tool_call_rate" ? [] : more;
  const twin = taken.some(
    (l) =>
      sameWindow(l, draft) &&
      sameScope(l, draft) &&
      (l.group ?? null) === group &&
      l.each_member === (group ? each : false) &&
      l.projects.length === chosen.length &&
      l.projects.every((p) => chosen.includes(p)),
  );
  const blocker =
    (!draft.amount ? t("kaeso.limits.enterAmount", "Enter an amount") : limitProblem(draft, currency)) ??
    (twin ? t("org.limits.twin", "The organization already has this limit for these providers, models and projects") : null) ??
    extrasProblem(draft, extras, currency);
  const preview = useLimitPreview(org, null, !limit && !limitProblem(draft, currency) && !group ? { ...limitBody(draft), projects: chosen } : null);
  const save = useApiMutation({
    mutationFn: async () => {
      const post = async (d: LimitDraft) =>
        data(await api.POST("/platform/v1/orgs/{org}/limits", { params: { path: { org } }, body: { ...limitBody(d), projects: chosen, ...whom } }));
      if (!limit)
        return addEach(draft, extras, post, (left, rest) => {
          setDraft(left);
          setMore(rest);
          void queryClient.invalidateQueries({ queryKey: LIMITS_KEY(org) });
        });
      return {
        count: 1,
        first: data(
          await api.PATCH("/platform/v1/orgs/{org}/limits/{limit}", {
            params: { path: { org, limit: limit.id }, header: ifMatch(limit) },
            body: {
              amount: draft.amount,
              hard: limitBody(draft).hard,
              alert_thresholds: limitBody(draft).alert_thresholds,
              projects: chosen,
              models: draft.models,
              providers: draft.providers,
            },
          }),
        ),
      };
    },
    invalidates: [LIMITS_KEY(org)],
    onSuccess: ({ first, count }) => {
      toast.success(
        limit
          ? t("org.limits.saved", "Saved the {limit}", { limit: limitDescription(first) })
          : count === 1
            ? t("org.limits.added", "Added the {limit}", { limit: limitDescription(first) })
            : t("org.limits.addedMany", "Added {count} limits", { count }),
      );
      onOpenChange(false);
    },
    onError: (error) => {
      if (error.status === 412) onOpenChange(false);
    },
  });
  const options = projects.filter((p) => !p.archived_at || chosen.includes(p.id)).map((p) => ({ value: p.id, label: p.name }));
  return (
    <Dialog
      busy={save.isPending}
      open={open}
      onOpenChange={onOpenChange}
      unsaved={unsaved}
      size="sm"
      title={limit ? t("org.limits.edit", "Edit limit") : t("org.limits.add", "Add limit")}
      {...(limit
        ? {
            description: t("kaeso.limits.editHint", "The {limit}; to change its kind or period, remove it and add another.", {
              limit: limitDescription(limit),
            }),
          }
        : {})}
      onSubmit={() => !blocker && save.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            loading={save.isPending}
            disabled={!!blocker}
            {...(blocker ? { disabledReason: blocker } : {})}
            onClick={() => save.mutate()}
          >
            {limit ? common.save() : t("org.limits.add", "Add limit")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        <LimitEditor
          org={org}
          value={draft}
          onChange={setDraft}
          models={models}
          fixedKind={!!limit}
          preview={<LimitPreviewLine preview={preview.data} kind={draft.kind} measure={draft.measure} />}
          alertHint={t("org.limits.alertAtHint", "Percent of the amount; the organization's owners and admins get an email at each.")}
          where={
            <>
              {!limit && firstGroup && (
                <Select
                  label={t("org.limits.appliesTo", "Applies to")}
                  value={group === null ? "org" : "group"}
                  onValueChange={(v) => setGroup(v === "group" ? firstGroup.id : null)}
                  options={[
                    { value: "org", label: t("org.limits.wholeOrg", "The organization") },
                    { value: "group", label: t("org.limits.aGroup", "A group") },
                  ]}
                />
              )}
              {group !== null && (
                <>
                  <Select
                    label={t("org.limits.group", "Group")}
                    disabled={!!limit}
                    options={(groups ?? [{ id: group, name: group }]).map((g) => ({ value: g.id, label: g.name }))}
                    value={group}
                    onValueChange={setGroup}
                  />
                  <Switch
                    label={t("org.limits.eachMember", "Each member on their own")}
                    description={
                      each
                        ? t("org.limits.eachMemberOn", "Each member of the group has the amount for themselves.")
                        : t("org.limits.eachMemberOff", "The group's members count together against the amount.")
                    }
                    checked={each}
                    disabled={!!limit}
                    onCheckedChange={setEach}
                  />
                </>
              )}
              <Combobox
                multiple
                label={t("org.limits.projects", "Counts requests in")}
                placeholder={chosen.length === 0 ? t("org.limits.allProjects", "All projects") : t("org.limits.addProject", "Add a project")}
                description={
                  chosen.length === 0
                    ? t("org.limits.allProjectsHint", "Every project, also those added later.")
                    : t("org.limits.someProjectsHint", "Only these projects; remove them all to count every project.")
                }
                options={options}
                value={chosen}
                onValueChange={setChosen}
              />
            </>
          }
        />
        {!limit && draft.kind !== "tool_call_rate" && !group && (
          <MoreLimits org={org} first={draft} models={models} currency={currency} value={more} onChange={setMore} />
        )}
      </div>
    </Dialog>
  );
}

function DeleteOrgLimitDialog({ org, limit, open, onOpenChange }: { org: string; limit: OrgLimitView; open: boolean; onOpenChange: (open: boolean) => void }) {
  const remove = useApiMutation({
    // The gateway answers 204 with no body.
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/limits/{limit}", { params: { path: { org, limit: limit.id }, header: ifMatch(limit) } });
    },
    invalidates: [LIMITS_KEY(org)],
    onSuccess: () => {
      onOpenChange(false);
      toast.success(t("org.limits.removed", "Removed the {limit}", { limit: limitDescription(limit) }));
    },
    onError: (error) => {
      if (error.status === 412) onOpenChange(false);
    },
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("org.limits.removeConfirm", "Remove the {limit}?", { limit: limitDescription(limit) })}
      description={t("org.limits.removeHint", "Requests in its projects are no longer counted against it. Each project's own limits stay.")}
      confirmLabel={t("org.limits.removeButton", "Remove limit")}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}
