import { useState, type ReactNode } from "react";
import { queryOptions, useQuery } from "@tanstack/react-query";
import { Button, Dialog, NumberInput, Select, Skeleton, Text } from "@logicplanes/kaeso-ui";
import { api, data, ifMatch } from "~/api/client";
import { fresh } from "~/api/fresh";
import type { AgentProtectionSettings, AgentProtectionView } from "~/api/generated/types";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { useSendsEmail } from "~/auth/sends-email";
import { LoadFailed } from "~/features/org/load-failed";
import { toast } from "~/shell/toast";
import { t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";

export const agentProtectionQuery = (org: string, project: string) =>
  queryOptions({
    queryKey: ["orgs", org, "projects", project, "agent-protection"],
    staleTime: fresh.moving,
    queryFn: async (): Promise<AgentProtectionView> =>
      data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/agent-protection", { params: { path: { org, project } } })),
  });

type InARow = "repeats" | "errors" | "stalls";
const IN_A_ROW: InARow[] = ["repeats", "errors", "stalls"];
type RuleId = InARow | "bursts";
const RULES: RuleId[] = [...IN_A_ROW, "bursts"];

const ruleName = (rule: RuleId) =>
  ({
    repeats: () => t("limits.protection.repeats", "Repeated steps"),
    errors: () => t("limits.protection.errors", "Repeated errors"),
    stalls: () => t("limits.protection.stalls", "Replies that add nothing"),
    bursts: () => t("limits.protection.bursts", "Bursts"),
  })[rule]();

const ruleHint = (rule: RuleId) =>
  ({
    repeats: () => t("limits.protection.repeatsHint", "The same tool calls get the same results, request after request."),
    errors: () => t("limits.protection.errorsHint", "The same error again and again, one a retry can't fix."),
    stalls: () => t("limits.protection.stallsHint", "Empty replies, or the same reply, each within two minutes."),
    bursts: () => t("limits.protection.burstsHint", "Far more requests in a minute than the session's own recent minutes."),
  })[rule]();

const actions = (mails: boolean) => [
  { value: "off", label: t("limits.protection.off", "Off") },
  {
    value: "alert",
    label: t("limits.protection.alert", "Alert"),
    description: mails
      ? t("limits.protection.alertHint", "Email and webhook to those who manage limits")
      : t("limits.protection.alertHintNoMail", "To webhooks; this install sends no email"),
  },
  { value: "slow", label: t("limits.protection.slow", "Slow down"), description: t("limits.protection.slowHint", "Its requests wait for 10 minutes") },
  { value: "stop", label: t("limits.protection.stop", "Stop"), description: t("limits.protection.stopHint", "Refuse its requests until it is resumed") },
];

const toUpdate = (v: AgentProtectionView): AgentProtectionSettings => ({
  repeats: v.repeats,
  errors: v.errors,
  stalls: v.stalls,
  bursts: v.bursts,
  slow_seconds: v.slow_seconds,
});

const whole = (n: number, least: number, most: number) => Number.isInteger(n) && n >= least && n <= most;

export function protectionProblem(d: AgentProtectionSettings): string | null {
  if (IN_A_ROW.some((r) => !whole(d[r].after, 3, 1000))) return t("limits.protection.afterRange", "Each rule trips after 3 to 1,000 requests in a row.");
  if (!whole(d.bursts.per_minute, 10, 100_000)) return t("limits.protection.perMinuteRange", "A burst is 10 to 100,000 requests a minute.");
  if (!whole(d.bursts.factor, 2, 100)) return t("limits.protection.factorRange", "A burst is 2 to 100 times the session's usual minute.");
  if (!whole(d.slow_seconds, 1, 60)) return t("limits.protection.slowRange", "Slowed requests wait 1 to 60 seconds.");
  return null;
}

const number = (v: string) => (v === "" ? 0 : Number(v));

export function AgentProtectionDialog({ org, project, canManage, onClose }: { org: string; project: string; canManage: boolean; onClose: () => void }) {
  const query = useQuery(agentProtectionQuery(org, project));
  if (!query.data)
    return (
      <Dialog open onOpenChange={(o) => !o && onClose()} size="md" title={t("limits.protection.title", "Agent protection")}>
        {query.isError ? (
          <LoadFailed query={query} title={t("limits.protection.loadFailed", "Agent protection couldn't load")} size="compact" />
        ) : (
          <Skeleton shape="line" lines={6} announce={t("limits.protection.loading", "Loading agent protection")} />
        )}
      </Dialog>
    );
  return <Editor key={query.data.revision} org={org} project={project} view={query.data} canManage={canManage} onClose={onClose} />;
}

function Editor({
  org,
  project,
  view,
  canManage,
  onClose,
}: {
  org: string;
  project: string;
  view: AgentProtectionView;
  canManage: boolean;
  onClose: () => void;
}) {
  const needs = useNeedsRight(org, project);
  const [draft, setDraft] = useState<AgentProtectionSettings>(() => toUpdate(view));
  const unsaved = useEdited(draft);
  const save = useApiMutation({
    mutationFn: async (d: AgentProtectionSettings): Promise<AgentProtectionView> =>
      data(
        await api.PATCH("/platform/v1/orgs/{org}/projects/{project}/agent-protection", {
          params: { path: { org, project }, header: ifMatch(view) },
          body: d,
        }),
      ),
    invalidates: [["orgs", org, "projects", project, "agent-protection"]],
    onSuccess: () => {
      onClose();
      toast.success(t("limits.protection.saved", "Agent protection saved"));
    },
  });
  const locked = canManage ? undefined : needs("limits.manage");
  const problem = protectionProblem(draft);
  const set = (patch: Partial<AgentProtectionSettings>) => setDraft((d) => ({ ...d, ...patch }));
  const lock = locked ? { disabled: true, disabledReason: locked } : {};
  const slows = RULES.some((r) => draft[r].action === "slow");
  // A rule's numbers are out of sight while it is off, so one that can't be saved goes back to what is stored.
  const act = (rule: RuleId, action: string) =>
    setDraft((d) => {
      const next = { ...d, [rule]: { ...d[rule], action } };
      if (action === "off" && protectionProblem({ ...view, [rule]: next[rule] })) next[rule] = { ...view[rule], action } as never;
      return RULES.some((r) => next[r].action === "slow") || whole(next.slow_seconds, 1, 60) ? next : { ...next, slow_seconds: view.slow_seconds };
    });
  return (
    <Dialog
      open
      busy={save.isPending}
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      size="md"
      title={t("limits.protection.title", "Agent protection")}
      description={t("limits.protection.hint", "Brakes for agents that keep going; each rule watches one session's requests.")}
      onSubmit={() => canManage && !problem && save.mutate(draft)}
      footer={
        canManage ? (
          <>
            <Button className="mr-auto" onClick={() => setDraft(view.recommended)}>
              {t("limits.protection.recommended", "Use recommended")}
            </Button>
            <Dialog.Close>
              <Button>{t("common.cancel", "Cancel")}</Button>
            </Dialog.Close>
            <Button
              variant="primary"
              disabled={!!problem}
              {...(problem ? { disabledReason: problem } : {})}
              loading={save.isPending}
              onClick={() => save.mutate(draft)}
            >
              {t("common.save", "Save")}
            </Button>
          </>
        ) : (
          <Dialog.Close>
            <Button>{t("common.close", "Close")}</Button>
          </Dialog.Close>
        )
      }
    >
      <div className="flex flex-col gap-16">
        {IN_A_ROW.map((rule) => (
          <Rule key={rule} rule={rule} action={draft[rule].action} onActionChange={(action) => act(rule, action)} locked={locked}>
            <NumberInput
              label={t("limits.protection.after", "After")}
              unit={t("limits.protection.inARow", "in a row")}
              value={String(draft[rule].after)}
              onValueChange={(v) => set({ [rule]: { ...draft[rule], after: number(v) } })}
              min="3"
              max="1000"
              step="1"
              {...lock}
            />
          </Rule>
        ))}
        <Rule rule="bursts" action={draft.bursts.action} onActionChange={(action) => act("bursts", action)} locked={locked}>
          <NumberInput
            label={t("limits.protection.atLeast", "At least")}
            unit={t("limits.protection.perMinute", "a minute")}
            value={String(draft.bursts.per_minute)}
            onValueChange={(v) => set({ bursts: { ...draft.bursts, per_minute: number(v) } })}
            min="10"
            step="1"
            {...lock}
          />
          <NumberInput
            label={t("limits.protection.timesUsual", "Times its usual")}
            unit="×"
            value={String(draft.bursts.factor)}
            onValueChange={(v) => set({ bursts: { ...draft.bursts, factor: number(v) } })}
            min="2"
            max="100"
            step="1"
            {...lock}
          />
        </Rule>
        {slows && (
          <NumberInput
            label={t("limits.protection.slowSeconds", "A slowed session's requests wait")}
            unit={t("limits.protection.seconds", "seconds")}
            value={String(draft.slow_seconds)}
            onValueChange={(v) => set({ slow_seconds: number(v) })}
            min="1"
            max="60"
            step="1"
            {...lock}
          />
        )}
      </div>
    </Dialog>
  );
}

/** What it watches, what then happens, and its numbers once something happens. */
function Rule({
  rule,
  action,
  onActionChange,
  locked,
  children,
}: {
  rule: RuleId;
  action: string;
  onActionChange: (action: string) => void;
  locked: string | undefined;
  children: ReactNode;
}) {
  const mails = useSendsEmail();
  return (
    <div role="group" aria-label={ruleName(rule)} className="flex flex-col gap-8">
      <div className="grid grid-cols-[minmax(0,1fr)_160px] items-center gap-x-16 gap-y-4 sm:gap-y-2">
        <Text weight="medium">{ruleName(rule)}</Text>
        <Select
          className="sm:row-span-2 sm:self-start"
          aria-label={t("limits.protection.actionOf", "{rule}: action", { rule: ruleName(rule) })}
          fullWidth
          value={action}
          onValueChange={onActionChange}
          options={actions(mails)}
          {...(locked ? { disabled: true, disabledReason: locked } : {})}
        />
        <Text variant="small" tone="secondary" className="col-span-2 sm:col-span-1">
          {ruleHint(rule)}
        </Text>
      </div>
      {action !== "off" && <div className="grid gap-12 sm:grid-cols-2">{children}</div>}
    </div>
  );
}
