import { useState } from "react";
import { useQueries, useQuery } from "@tanstack/react-query";
import { AlertDialog, Button, Dialog, DialogScope, Empty, Icon, LimitMeter, Section, Skeleton, Text, icons } from "@logicplanes/kaeso-ui";
import { toast } from "~/shell/toast";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data, ifMatch } from "~/api/client";
import type { LimitView, OrgLimitView } from "~/api/generated/types";
import { limitsQuery, type LimitFilter } from "~/api/queries/limits";
import { orgLimitsQuery } from "~/api/queries/org-limits";
import { useOrgRights } from "~/auth/session";
import { LoadFailed } from "~/features/org/load-failed";
import { catalogueQuery } from "~/api/queries/models";
import { useApiMutation } from "~/auth/mutation";
import { limitDescription, limitKindLabel, windowLabel } from "~/format/labels";
import { alertMarks } from "~/format/alert-marks";
import { limitAmount, limitUse, type LimitFigureText } from "~/format/limit-use";
import { locale, t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";
import { parentConflict, parentFilters, type ParentLimit } from "./limit-checks";
import { LimitFigure } from "./limit-figure";
import { useOrgCurrency } from "./org-money";
import { LimitEditor, alertThresholds, draftOf, limitBody, limitProblem, newLimit, scopeOf, type LimitDraft } from "./limit-editor";
import { ScopeNames, everyRequest, scopeEntries, scopeModels, useScopeNames, type ScopeModel } from "./limit-scope";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";

export type LimitOwner = { kind: "user" | "service_account"; id: string };

/** The limits a new one in the project must stay within: those above it in the project, and the organization's that count the project. */
export function useParentLimits(org: string, project: string, target: { level: "project" | "member" | "key" }, owner?: LimitOwner): ParentLimit[] {
  const results = useQueries({ queries: parentFilters(target, owner).map((f) => limitsQuery(org, project, f)) });
  const above = useQuery({ ...orgLimitsQuery(org, { project }), enabled: useOrgRights(org).has("org.limits.view") });
  return [...results.flatMap((r) => r.data ?? []), ...(above.data ?? []).map((l: OrgLimitView) => ({ ...l, level: "org" as const }))];
}

export function limitBlocker(draft: LimitDraft, parents: readonly ParentLimit[], currency: string, models: readonly ScopeModel[] = []): string | null {
  if (!draft.amount) return t("kaeso.limits.enterAmount", "Enter an amount");
  const own = limitProblem(draft, currency);
  if (own) return own;
  const over = parentConflict(draft, parents, models);
  return over
    ? t(
        "kaeso.limits.higherThanAbove",
        "Higher than the {level, select, org {organization's} project {project's} other {member's}} {limit}; a lower level can't be higher than the one above it",
        { level: over.level, limit: limitDescription(over) },
      )
    : null;
}

export type LimitTarget =
  { level: "project" } | { level: "member"; user: string } | { level: "member"; service_account: string } | { level: "key"; key: string };

export function LimitsSection({
  org,
  project,
  filter,
  target,
  canEdit,
  empty,
  owner,
}: {
  org: string;
  project: string;
  filter: LimitFilter;
  target: LimitTarget;
  canEdit: boolean;
  empty: string;
  owner?: LimitOwner | undefined;
}) {
  const limits = useQuery(limitsQuery(org, project, filter));
  const parents = useParentLimits(org, project, target, owner);
  const catalogue = useQuery(catalogueQuery(org, project));
  const [draft, setDraft] = useState<LimitDraft | null>(null);
  const currency = useOrgCurrency(org);
  const models = scopeModels(catalogue.data ?? []);
  const blocker = draft && limitBlocker(draft, parents, currency, models);
  const add = useApiMutation({
    mutationFn: async (d: LimitDraft) =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/limits", {
          params: { path: { org, project } },
          body: { ...target, ...limitBody(d) },
        }),
      ),
    invalidates: [["orgs", org, "projects", project, "limits"]],
    onSuccess: () => {
      setDraft(null);
      toast.success(t("kaeso.limits.added", "Limit added"));
    },
  });
  return (
    <Section
      title={t("kaeso.limits.title", "Limits")}
      spacing="none"
      actions={
        canEdit && !draft ? (
          <Button size="sm" variant="ghost" leadingIcon={icons.add} onClick={() => setDraft(newLimit())}>
            {t("kaeso.limits.add", "Add limit")}
          </Button>
        ) : undefined
      }
    >
      <div className="flex flex-col gap-16">
        {limits.isPending ? (
          <Skeleton announce lines={2} />
        ) : limits.isError ? (
          <LoadFailed size="compact" query={limits} title={t("kaeso.limits.loadFailed", "The limits couldn't load")} />
        ) : (
          limits.data.length === 0 && !draft && <Empty size="compact" title={empty} />
        )}
        {(limits.data ?? []).map((l) => (
          <LimitRow key={l.id} org={org} project={project} limit={l} canEdit={canEdit} />
        ))}
        {draft && (
          <div className="flex flex-col gap-12">
            <LimitEditor org={org} value={draft} onChange={setDraft} models={models} />
            <div className="flex gap-8">
              <Button
                size="sm"
                variant="primary"
                disabled={!!blocker}
                {...(blocker ? { disabledReason: blocker } : {})}
                loading={add.isPending}
                onClick={() => add.mutate(draft)}
              >
                {t("kaeso.limits.add", "Add limit")}
              </Button>
              <Button size="sm" onClick={() => setDraft(null)}>
                {t("common.cancel", "Cancel")}
              </Button>
            </div>
          </div>
        )}
      </div>
    </Section>
  );
}

export function useLimitText(org: string, project: string, limit: LimitView) {
  const { providerName, models } = useScopeNames(org, project);
  return limitText(limit, models, providerName);
}

type LimitOfAnyLevel = Pick<LimitView, "kind" | "period" | "rolling" | "amount" | "used" | "observed" | "currency" | "resets_at" | "models" | "providers">;

/** How a limit reads: its use, what it counts and when it resets. */
const KIND_ICON = { spend: icons.budget, requests: icons.requestLog, tokens: icons.stack } as const;

/** The icon of what a limit counts (spend, requests or tokens), leading its row in a list. */
export function LimitKindGlyph({ kind }: { kind: keyof typeof KIND_ICON }) {
  return <Icon icon={KIND_ICON[kind]} size="sm" />;
}

const COUNTS_CALLS = new Set(["request_rate", "tool_call_rate", "tool_call_budget", "duration"]);

const minutes = (amount: string): LimitFigureText => {
  const text = t("kaeso.limits.minutes", "{count} min", { count: Number(amount) });
  return { short: text, exact: text };
};

const perSession = (amount: LimitFigureText): LimitFigureText => ({
  short: t("kaeso.limits.perSession", "{amount} per session", { amount: amount.short }),
  exact: t("kaeso.limits.perSession", "{amount} per session", { amount: amount.exact }),
});

export function limitText(limit: LimitOfAnyLevel, models: readonly ScopeModel[], providerName: (id: string) => string) {
  const money = limit.kind === "spend_budget";
  const entries = scopeEntries(limit, models, providerName);
  return {
    kind: (money ? "spend" : COUNTS_CALLS.has(limit.kind) ? "requests" : "tokens") as "spend" | "requests" | "tokens",
    // Each session has a use of its own, so a session's limit shows only its amount.
    value:
      limit.period === "session"
        ? perSession(limit.kind === "duration" ? minutes(limit.amount) : limitAmount(limit.kind, limit.amount, { currency: limit.currency }))
        : limitUse(limit, (values) => t("kaeso.limits.usedOf", "{used} of {amount}", values)),
    // The part of the use that sources reported: counted and alerted on, never stopped.
    observed: limit.observed && Number(limit.observed) > 0 ? limitAmount(limit.kind, limit.observed, { currency: limit.currency }).short : undefined,
    scope:
      limit.kind === "tool_call_rate"
        ? t("kaeso.limits.allTools", "All tools")
        : everyRequest(limit)
          ? t("kaeso.limits.allModels", "All models")
          : new Intl.ListFormat(locale(), { type: "conjunction" }).format(entries.map((e) => e.name)),
    resets:
      limit.period === "minute"
        ? t("kaeso.limits.overLastMinute", "Over the last minute")
        : limit.period === "session"
          ? t("kaeso.limits.eachSession", "Each session on its own")
          : limit.rolling
            ? t("kaeso.limits.rollingFrees", "Frees up hour by hour")
            : limit.resets_at
              ? t("kaeso.limits.resets", "Resets {when}", { when: formatRelative(limit.resets_at) })
              : t("kaeso.limits.neverResets", "Never resets"),
  };
}

/** A limit's quiet line in a list: what it limits where the title doesn't say it, its window, what it counts and whose. */
export function LimitLine({
  limit,
  models,
  providerName,
  named = false,
  where,
}: {
  limit: LimitOfAnyLevel & Pick<LimitView, "measure">;
  models: readonly ScopeModel[];
  providerName: (id: string) => string;
  named?: boolean;
  where?: string | undefined;
}) {
  const text = limitText(limit, models, providerName);
  const observed = text.observed && t("limits.observedShort", "{amount} reported by sources", { amount: text.observed });
  return (
    <>
      {[named && limitKindLabel(limit.kind, limit.measure), windowLabel(limit), ""].filter((x) => x !== false).join(" · ")}
      {everyRequest(limit) ? text.scope : <ScopeNames scope={limit} models={models} providerName={providerName} />}
      {["", where, observed].filter((x) => x !== undefined).join(" · ")}
    </>
  );
}

function LimitRow({ org, project, limit, canEdit }: { org: string; project: string; limit: LimitView; canEdit: boolean }) {
  const [deleting, setDeleting] = useState(false);
  const [editing, setEditing] = useState(false);
  const text = useLimitText(org, project, limit);
  return (
    <div className="flex items-start gap-12">
      <div className="min-w-0 flex-1">
        {limit.period === "session" ? (
          <div className="flex flex-col gap-2">
            <Text truncate>{limitKindLabel(limit.kind, limit.measure)}</Text>
            <Text variant="small" tone="secondary">
              {`${windowLabel(limit)} · ${text.scope} · `}
              <LimitFigure figure={text.value} />
            </Text>
          </div>
        ) : (
          <LimitMeter
            kind={text.kind}
            scope={limitKindLabel(limit.kind, limit.measure)}
            window={`${windowLabel(limit)} · ${text.scope}`}
            used={Number(limit.used ?? 0)}
            limit={Number(limit.amount)}
            valueLabel={<LimitFigure figure={text.value} />}
            alerts={alertMarks(limit)}
            hard={limit.hard}
            resets={text.resets}
          />
        )}
        {text.observed && (
          <Text variant="small" tone="secondary" className="mt-4">
            {t("kaeso.limits.observedNote", "{amount} of it reported by sources; Kaeso counts it but can't stop those requests.", { amount: text.observed })}
          </Text>
        )}
      </div>
      {canEdit && (
        <span className="flex items-center gap-4">
          <Button
            variant="ghost"
            icon={icons.edit}
            aria-label={t("kaeso.limits.editThe", "Edit the {limit}", { limit: limitDescription(limit) })}
            size="sm"
            onClick={() => setEditing(true)}
          />
          <Button
            variant="ghost"
            icon={icons.delete}
            aria-label={t("kaeso.limits.removeThe", "Remove the {limit}", { limit: limitDescription(limit) })}
            size="sm"
            onClick={() => setDeleting(true)}
          />
        </span>
      )}
      {editing && <EditLimitDialog org={org} project={project} limit={limit} onClose={() => setEditing(false)} />}
      <RemoveLimitDialog org={org} project={project} limit={limit} open={deleting} onOpenChange={setDeleting} />
    </div>
  );
}

export function EditLimitDialog({
  org,
  project,
  limit,
  onClose,
  onRemove,
}: {
  org: string;
  project: string;
  limit: LimitView;
  onClose: () => void;
  onRemove?: (() => void) | undefined;
}) {
  const catalogue = useQuery(catalogueQuery(org, project));
  const models = scopeModels(catalogue.data ?? []);
  const currency = useOrgCurrency(org);
  const [editing, setEditing] = useState<LimitDraft>(() => draftOf(limit));
  const unsaved = useEdited(editing);
  const update = useApiMutation({
    mutationFn: async (d: LimitDraft) =>
      data(
        await api.PATCH("/platform/v1/orgs/{org}/projects/{project}/limits/{limit}", {
          params: { path: { org, project, limit: limit.id }, header: ifMatch(limit) },
          body: {
            amount: d.amount,
            alert_thresholds: alertThresholds(d),
            ...scopeOf(d),
            ...(d.kind === "token_budget" || d.kind === "spend_budget" ? { hard: d.hard } : {}),
          },
        }),
      ),
    invalidates: [["orgs", org, "projects", project, "limits"]],
    onSuccess: () => {
      onClose();
      toast.success(t("kaeso.limits.saved", "Limit saved"));
    },
    onError: (error) => {
      if (error.status === 412) onClose();
    },
  });
  const problem = limitProblem(editing, limit.currency ?? currency);
  return (
    <Dialog
      busy={update.isPending}
      open
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      size="sm"
      title={t("kaeso.limits.edit", "Edit limit")}
      description={t("kaeso.limits.editHint", "The {limit}; to change its kind or period, remove it and add another.", {
        limit: limitDescription(limit),
      })}
      onSubmit={() => !problem && update.mutate(editing)}
      footer={
        <>
          {onRemove && (
            <Button variant="danger-secondary" className="mr-auto foot:basis-full" disabled={update.isPending} onClick={onRemove}>
              {t("kaeso.limits.remove", "Remove limit")}
            </Button>
          )}
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!!problem}
            {...(problem ? { disabledReason: problem } : {})}
            loading={update.isPending}
            onClick={() => update.mutate(editing)}
          >
            {t("kaeso.limits.save", "Save limit")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        <LimitEditor org={org} value={editing} onChange={setEditing} models={models} fixedKind />
      </div>
    </Dialog>
  );
}

interface RemoveLimitProps {
  org: string;
  project: string;
  limit: LimitView;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function RemoveLimitDialog(props: RemoveLimitProps) {
  return (
    <DialogScope open={props.open}>
      <RemoveLimitConfirm {...props} />
    </DialogScope>
  );
}

function RemoveLimitConfirm({ org, project, limit, open, onOpenChange }: RemoveLimitProps) {
  const remove = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/projects/{project}/limits/{limit}", {
        params: { path: { org, project, limit: limit.id }, header: ifMatch(limit) },
      });
    },
    invalidates: [["orgs", org, "projects", project, "limits"]],
    onSuccess: () => {
      onOpenChange(false);
      toast(t("kaeso.limits.removed", "Limit removed"));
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
      title={t("kaeso.limits.removeTitle", "Remove limit?")}
      description={tRich("kaeso.limits.removeHint", "The {limit} stops applying; the levels above it still do.", {
        limit: <Named>{limitDescription(limit)}</Named>,
      })}
      confirmLabel={t("kaeso.limits.remove", "Remove limit")}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}
