import { useLayoutEffect, useRef } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  Banner,
  Button,
  Checkbox,
  CheckboxGroup,
  CodeBlock,
  Code,
  Collapsible,
  Combobox,
  Input,
  KeyValue,
  Menu,
  Segmented,
  Select,
  Text,
  Textarea,
  icons,
} from "@logicplanes/kaeso-ui";
import { FlowWorkspace } from "@logicplanes/kaeso-ui/flow-canvas";
import { retriesLabel } from "../../settings/retries-row";
import { ModelPicker, type ModelPickerOption, type ModelPickerProvider } from "@logicplanes/kaeso-ui/playground";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import type { RouteFailure, RouteFeature, RouteFormat, RouteRule, TraceRanking } from "~/api/generated/types";
import { allKeysQuery } from "~/api/queries/keys";
import { projectMembersQuery, serviceAccountsQuery } from "~/api/queries/members";
import { useModelApiOrigin } from "~/auth/addresses";
import { dialectLabel } from "~/format/labels";
import { t } from "~/i18n";
import { usePhone } from "~/shell/use-phone";
import { CodeText } from "~/kaeso/code-text";
import { tRich } from "~/i18n/rich";
import {
  BEST_BY,
  CLASSIFY_TIMEOUT,
  CLASSIFY_TOKENS,
  DEFAULT_QUESTION,
  FAILURES,
  MAX_BRANCHES,
  MAX_DESCRIPTION,
  MAX_LABEL,
  MAX_LABELS,
  MAX_QUESTION,
  MAX_RULES,
  MAX_TIMEOUT,
  MIN_BRANCHES,
  READS,
  TEMPLATES,
  blankLabel,
  defaultRule,
  emptyModel,
  headerProblem,
  labelProblem,
  shareEvenly,
  freshId,
  moves,
  removals,
  type BestBy,
  type DraftBest,
  type DraftClassify,
  type DraftCondition,
  type DraftModel,
  type DraftRule,
  type DraftSplit,
  type DraftStep,
  type Problem,
  type Move,
  type Removal,
  type Template,
} from "./draft";
import {
  moveLabel,
  bestNumber,
  bestValue,
  byHint,
  byLabel,
  failureHint,
  failureLabel,
  featureLabel,
  fieldLabel,
  headerHint,
  kindLabel,
  problemLabel,
  readsHint,
  readsLabel,
  templateHint,
  templateLabel,
  weightLabel,
} from "./labels";

export type FieldErrors = ReadonlyMap<string, { field: string; message: string }>;

export type InspectorContext = {
  org: string;
  project: string;
  root: DraftStep;
  readOnly: boolean;
  options: ModelPickerOption[];
  /** The models a classify step can ask: those that answer choice questions. */
  deciders: ModelPickerOption[];
  providers: ModelPickerProvider[];
  problems: ReadonlyMap<string, Problem[]>;
  errors: FieldErrors;
  numbers: ReadonlyMap<string, BestNumbers>;
  numbersShown: boolean;
  numbersFor: { tokens: number; streamed: boolean };
  stepName: (step: DraftStep) => string;
  onChange: (id: string, change: (step: DraftStep) => DraftStep, coalesce?: string) => void;
  onRemove: (id: string, how: Removal) => void;
  onMove: (id: string, to: Move) => void;
  onAddFallback: (id: string) => void;
};

export type BestNumbers = TraceRanking;

const HEADER_EXAMPLE = "x-plan";
const SPLIT_HEADER_EXAMPLE = "x-user-id";
const MODEL_FIELD = "model";
const SNIPPETS = { curl: "curl", python: "Python", ts: "TypeScript" } as const;

const FORMATS: readonly RouteFormat[] = [
  "openai_chat",
  "openai_responses",
  "anthropic_messages",
  "openai_embeddings",
  "gemini",
  "gemini_embeddings",
  "openai_decisions",
  "system_one",
  "gemini_decisions",
  "cohere_rerank",
];
const FEATURES: readonly RouteFeature[] = ["images", "pdfs", "tools", "reasoning", "structured_output", "streaming"];

const update = <T extends DraftStep>(ctx: InspectorContext, step: T, change: (s: T) => T, coalesce?: string) =>
  ctx.onChange(step.id, (s) => change(s as T), coalesce);

const fieldError = (ctx: InspectorContext, id: string, field: string) => {
  const e = ctx.errors.get(id);
  return e && (e.field === field || e.field.startsWith(`${field}.`)) ? e.message : undefined;
};

function StepProblems({ ctx, id }: { ctx: InspectorContext; id: string }) {
  const found = ctx.problems.get(id) ?? [];
  const server = ctx.errors.get(id);
  if (!found.length && !server) return null;
  return <Banner tone="warning">{server ? server.message : found.map(problemLabel).join(" · ")}</Banner>;
}

/** What can be done with the step as a whole. A phone moves it here too, in the thumb's reach, not only in its menu on the canvas. */
function StepActions({ ctx, step }: { ctx: InspectorContext; step: DraftStep }) {
  const phone = usePhone();
  const shifts = phone && !ctx.readOnly ? moves(ctx.root, step.id) : [];
  const buttons = useRef(new Map<string, HTMLElement>());
  const moved = useRef(false);
  // A step that has become the first or the last has only the other way left, which takes the focus of the one pressed.
  useLayoutEffect(() => {
    if (moved.current && document.activeElement === document.body) [...buttons.current.values()][0]?.focus();
    moved.current = false;
  });
  return (
    <>
      {shifts.map((to) => (
        <Button
          key={to}
          ref={(el) => void (el ? buttons.current.set(to, el) : buttons.current.delete(to))}
          size="sm"
          icon={to === "earlier" ? icons.moveUp : icons.moveDown}
          aria-label={moveLabel[to]()}
          onClick={() => {
            moved.current = true;
            ctx.onMove(step.id, to);
          }}
        />
      ))}
      <RemoveMenu ctx={ctx} step={step} />
    </>
  );
}

function RemoveMenu({ ctx, step }: { ctx: InspectorContext; step: DraftStep }) {
  const ways = removals(ctx.root, step.id);
  if (ctx.readOnly || ways.length === 0) return null;
  const label = (how: Removal) => {
    switch (how.kind) {
      case "branch":
        return t("models.route.removeBranch", "Remove this branch");
      case "step":
        return t("models.route.removeStep", "Remove step");
      case "keep":
        return how.edge === "then" ? t("models.route.keepThen", "Remove, keep Then") : t("models.route.keepElse", "Remove, keep Else");
      case "keepBranch":
        return "weight" in how.branch
          ? t("models.route.keepBranch", "Remove, keep the {weight} branch", { weight: weightLabel(how.branch.weight) })
          : "label" in how.branch
            ? t("models.route.keepLabel", "Remove, keep the {label} branch", { label: how.branch.label.trim() || ctx.stepName(how.branch.step) })
            : t("models.route.keepBranchNamed", "Remove, keep {name}", { name: ctx.stepName(how.branch.step) });
    }
  };
  const [only] = ways;
  if (ways.length === 1 && only)
    return (
      <Button variant="danger-secondary" size="sm" leadingIcon={icons.delete} onClick={() => ctx.onRemove(step.id, only)}>
        {label(only)}
      </Button>
    );
  return (
    <Menu>
      <Menu.Trigger>
        <Button variant="danger-secondary" size="sm" leadingIcon={icons.delete}>
          {t("models.route.remove", "Remove")}
        </Button>
      </Menu.Trigger>
      <Menu.Content align="end">
        {ways.map((how, i) => (
          <Menu.Item key={i} variant="danger" onClick={() => ctx.onRemove(step.id, how)}>
            {label(how)}
          </Menu.Item>
        ))}
      </Menu.Content>
    </Menu>
  );
}

export function ModelPanel({ ctx, step }: { ctx: InspectorContext; step: DraftModel }) {
  const set = (change: Partial<DraftModel>, coalesce?: string) => update(ctx, step, (s) => ({ ...s, ...change }), coalesce);
  return (
    <FlowWorkspace.Panel
      title={kindLabel.model()}
      description={t("models.route.modelHint", "Calls a model; when it fails as checked below, its fallback takes over.")}
      actions={<StepActions ctx={ctx} step={step} />}
    >
      <StepProblems ctx={ctx} id={step.id} />
      <ModelPicker
        label={t("models.route.model", "Model")}
        appearance="default"
        size="md"
        fullWidth
        placeholder={t("models.chooseModel", "Choose a model")}
        value={step.model}
        onValueChange={(model: string) => set({ model })}
        options={ctx.options}
        providers={ctx.providers}
        disabled={ctx.readOnly}
        error={fieldError(ctx, step.id, "model")}
      />
      <CheckboxGroup
        aria-label={t("models.route.fallsBackWhen", "Falls back when")}
        value={step.fall_back_on}
        disabled={ctx.readOnly}
        onValueChange={(v) => set({ fall_back_on: FAILURES.filter((f) => v.includes(f)) })}
      >
        <Text variant="small" weight="medium">
          {t("models.route.fallsBackWhen", "Falls back when")}
        </Text>
        {FAILURES.map((f: RouteFailure) => (
          <Checkbox key={f} value={f} label={failureLabel[f]()} description={failureHint[f]()} disabled={ctx.readOnly} />
        ))}
      </CheckboxGroup>
      {!step.fallback && !ctx.readOnly && (
        <Button variant="secondary" leadingIcon={icons.add} onClick={() => ctx.onAddFallback(step.id)}>
          {t("models.route.addFallbackModel", "Add a fallback model")}
        </Button>
      )}
      <Input
        label={t("models.route.timeout", "Timeout in seconds")}
        description={t("models.route.timeoutHint", "How long to wait for the first byte before falling back; empty uses the model's.")}
        inputMode="numeric"
        optional
        disabled={ctx.readOnly}
        value={step.timeout_seconds === null ? "" : String(step.timeout_seconds)}
        placeholder={t("models.route.timeoutPlaceholder", "The model's timeout")}
        error={
          fieldError(ctx, step.id, "timeout_seconds") ??
          (step.timeout_seconds !== null && (step.timeout_seconds < 1 || step.timeout_seconds > MAX_TIMEOUT)
            ? t("models.route.timeoutRange", "Enter 1 to 3600 seconds.")
            : undefined)
        }
        onChange={(e) => {
          const text = e.target.value.replace(/[^\d]/g, "");
          set({ timeout_seconds: text === "" ? null : Number(text) }, `timeout:${step.id}`);
        }}
      />
      <Select
        label={t("models.route.retries", "Try again")}
        description={t("models.route.retriesHint", "After a dropped connection, a 5xx or an overloaded provider, before falling back; never after a timeout.")}
        fullWidth
        disabled={ctx.readOnly}
        value={step.retries === null ? "project" : String(step.retries)}
        error={fieldError(ctx, step.id, "retries")}
        onValueChange={(v) => set({ retries: v === "project" ? null : Number(v) })}
        options={[
          { value: "project", label: t("models.route.retriesProject", "The project's setting") },
          ...[0, 1, 2, 3].map((n) => ({ value: String(n), label: retriesLabel(n) })),
        ]}
      />
    </FlowWorkspace.Panel>
  );
}

function RuleValue({ ctx, step, rule }: { ctx: InspectorContext; step: DraftCondition; rule: DraftRule }) {
  const set = (next: RouteRule, coalesce?: string) =>
    update(ctx, step, (s) => ({ ...s, rules: s.rules.map((r) => (r.id === rule.id ? { ...next, id: rule.id } : r)) }), coalesce);
  const keys = useQuery({ ...allKeysQuery(ctx.org, ctx.project), enabled: rule.field === "key" });
  const members = useQuery({ ...projectMembersQuery(ctx.org, ctx.project), enabled: rule.field === "member" });
  const accounts = useQuery({ ...serviceAccountsQuery(ctx.org, ctx.project), enabled: rule.field === "service_account" });
  const disabled = ctx.readOnly;
  const setOps = [
    { value: "in", label: t("models.route.op.in", "Is one of") },
    { value: "not_in", label: t("models.route.op.notIn", "Is none of") },
  ];
  switch (rule.field) {
    case "header": {
      const presence = rule.op === "present" || rule.op === "absent";
      return (
        <>
          <Input
            aria-label={t("models.route.headerName", "Header name")}
            placeholder={HEADER_EXAMPLE}
            value={rule.name}
            disabled={disabled}
            onChange={(e) => set({ ...rule, name: e.target.value.toLowerCase() }, `name:${rule.id}`)}
          />
          <Select
            aria-label={t("models.route.comparison", "Comparison")}
            fullWidth
            className={presence ? WIDE : undefined}
            disabled={disabled}
            value={rule.op}
            onValueChange={(op: string) => set({ ...rule, op: op as typeof rule.op, value: op === "present" || op === "absent" ? null : (rule.value ?? "") })}
            options={[
              { value: "equals", label: t("models.route.op.equals", "Is") },
              { value: "not_equals", label: t("models.route.op.notEquals", "Isn't") },
              { value: "contains", label: t("models.route.op.contains", "Contains") },
              { value: "present", label: t("models.route.op.present", "Is sent") },
              { value: "absent", label: t("models.route.op.absent", "Isn't sent") },
            ]}
          />
          {!presence && (
            <Input
              aria-label={t("models.route.headerValue", "Header value")}
              placeholder={t("models.route.headerValueExample", "paid")}
              maxLength={200}
              value={String(rule.value)}
              disabled={disabled}
              onChange={(e) => set({ ...rule, value: e.target.value }, `value:${rule.id}`)}
            />
          )}
        </>
      );
    }
    case "format":
      return (
        <>
          <Select
            aria-label={t("models.route.comparison", "Comparison")}
            fullWidth
            disabled={disabled}
            value={rule.op}
            onValueChange={(op: string) => set({ ...rule, op: op as typeof rule.op })}
            options={setOps}
          />
          <Select
            aria-label={t("models.route.formats", "API formats")}
            multiple
            fullWidth
            className={WIDE}
            disabled={disabled}
            placeholder={t("models.route.chooseFormats", "Choose formats")}
            value={rule.value}
            onValueChange={(v: string[]) => set({ ...rule, value: FORMATS.filter((f) => v.includes(f)) })}
            options={FORMATS.map((f) => ({ value: f, label: dialectLabel(f) }))}
          />
        </>
      );
    case "feature":
      return (
        <>
          <Select
            aria-label={t("models.route.comparison", "Comparison")}
            fullWidth
            disabled={disabled}
            value={rule.op}
            onValueChange={(op: string) => set({ ...rule, op: op as typeof rule.op })}
            options={[
              { value: "used", label: t("models.route.op.used", "Uses") },
              { value: "not_used", label: t("models.route.op.notUsed", "Doesn't use") },
            ]}
          />
          <Select
            aria-label={fieldLabel.feature()}
            fullWidth
            className={WIDE}
            disabled={disabled}
            value={rule.value}
            onValueChange={(v: string) => set({ ...rule, value: v as RouteFeature })}
            options={FEATURES.map((f) => ({ value: f, label: featureLabel[f]() }))}
          />
        </>
      );
    case "input_tokens":
      return (
        <>
          <Select
            aria-label={t("models.route.comparison", "Comparison")}
            fullWidth
            disabled={disabled}
            value={rule.op}
            onValueChange={(op: string) => set({ ...rule, op: op as typeof rule.op })}
            options={[
              { value: "at_least", label: t("models.route.op.atLeast", "At least") },
              { value: "below", label: t("models.route.op.below", "Fewer than") },
            ]}
          />
          <Input
            aria-label={fieldLabel.input_tokens()}
            className={WIDE}
            inputMode="numeric"
            disabled={disabled}
            value={rule.value ? String(rule.value) : ""}
            placeholder="100000"
            onChange={(e) => {
              const text = e.target.value.replace(/[^\d]/g, "");
              set({ ...rule, value: text === "" ? 0 : Number(text) }, `tokens:${rule.id}`);
            }}
          />
        </>
      );
    case "key":
    case "member":
    case "service_account": {
      const options =
        rule.field === "key"
          ? listed(keys.data, (k) => ({ value: k.id, label: k.name, description: k.redacted }))
          : rule.field === "member"
            ? listed(members.data, (m) => ({ value: m.user.id, label: m.user.name }))
            : listed(accounts.data, (a) => ({ value: a.id, label: a.name }));
      const loading = rule.field === "key" ? keys.isPending : rule.field === "member" ? members.isPending : accounts.isPending;
      return (
        <>
          <Select
            aria-label={t("models.route.comparison", "Comparison")}
            fullWidth
            disabled={disabled}
            value={rule.op}
            onValueChange={(op: string) => set({ ...rule, op: op as typeof rule.op })}
            options={setOps}
          />
          <Combobox
            aria-label={fieldLabel[rule.field]()}
            className={WIDE}
            multiple
            disabled={disabled}
            loading={loading}
            placeholder={t("models.route.chooseWho", "Search by name")}
            value={rule.value}
            onValueChange={(v: string[]) => set({ ...rule, value: v } as RouteRule)}
            options={options}
          />
        </>
      );
    }
  }
}

const WIDE = "col-span-2";

const listed = <T, O>(items: T[] | undefined, option: (item: T) => O): O[] => (items ?? []).map(option);

function blankRule(field: RouteRule["field"], id: string): DraftRule {
  switch (field) {
    case "header":
      return { id, field, name: "", op: "equals", value: "" };
    case "format":
      return { id, field, op: "in", value: ["anthropic_messages"] };
    case "feature":
      return { id, field, op: "used", value: "images" };
    case "input_tokens":
      return { id, field, op: "at_least", value: 100_000 };
    default:
      return { id, field, op: "in", value: [] };
  }
}

export function ConditionPanel({ ctx, step }: { ctx: InspectorContext; step: DraftCondition }) {
  const set = (change: (s: DraftCondition) => DraftCondition) => update(ctx, step, change);
  return (
    <FlowWorkspace.Panel
      title={kindLabel.condition()}
      description={t("models.route.conditionHint", "Requests that match the rules take Then; every other request takes Else.")}
      actions={<StepActions ctx={ctx} step={step} />}
    >
      <StepProblems ctx={ctx} id={step.id} />
      {step.rules.length > 1 && (
        <Segmented
          aria-label={t("models.route.match", "How rules combine")}
          fullWidth
          disabled={ctx.readOnly}
          value={step.match}
          onValueChange={(v) => set((s) => ({ ...s, match: v === "any" ? "any" : "all" }))}
          options={[
            { value: "all", label: t("models.route.matchAll", "All rules hold") },
            { value: "any", label: t("models.route.matchAny", "Any rule holds") },
          ]}
        />
      )}
      {step.rules.map((rule, i) => (
        <section key={rule.id} aria-labelledby={`${rule.id}-label`} className="flex flex-col gap-8">
          <div className="flex items-center justify-between gap-8">
            <Text id={`${rule.id}-label`} variant="small" weight="medium">
              {t("models.route.ruleN", "Rule {n}", { n: formatNumber(i + 1) })}
            </Text>
            {!ctx.readOnly && step.rules.length > 1 && (
              <Button
                icon={icons.close}
                size="xs"
                variant="ghost"
                aria-label={t("models.route.removeRule", "Remove rule {n}", { n: formatNumber(i + 1) })}
                onClick={() => set((s) => ({ ...s, rules: s.rules.filter((r) => r.id !== rule.id) }))}
              />
            )}
          </div>
          <div className="grid grid-cols-2 gap-8">
            <Select
              aria-label={t("models.route.ruleField", "What the rule reads")}
              fullWidth
              disabled={ctx.readOnly}
              value={rule.field}
              onValueChange={(field: string) =>
                set((s) => ({ ...s, rules: s.rules.map((r) => (r.id === rule.id ? blankRule(field as RouteRule["field"], r.id) : r)) }))
              }
              options={(Object.keys(fieldLabel) as RouteRule["field"][]).map((f) => ({ value: f, label: fieldLabel[f]() }))}
            />
            <RuleValue ctx={ctx} step={step} rule={rule} />
          </div>
        </section>
      ))}
      {!ctx.readOnly && step.rules.length < MAX_RULES && (
        <Button variant="secondary" leadingIcon={icons.add} onClick={() => set((s) => ({ ...s, rules: [...s.rules, defaultRule()] }))}>
          {t("models.route.addRule", "Add rule")}
        </Button>
      )}
    </FlowWorkspace.Panel>
  );
}

export function SplitPanel({ ctx, step }: { ctx: InspectorContext; step: DraftSplit }) {
  const set = (change: (s: DraftSplit) => DraftSplit, coalesce?: string) => update(ctx, step, change, coalesce);
  const total = step.branches.reduce((n, b) => n + b.weight, 0);
  const headerIssue = step.header.trim() ? headerProblem(step.header) : undefined;
  return (
    <FlowWorkspace.Panel
      title={kindLabel.split()}
      description={t("models.route.splitHint", "Sends each request down one branch, by the branches' weights.")}
      actions={<StepActions ctx={ctx} step={step} />}
    >
      <StepProblems ctx={ctx} id={step.id} />
      <Segmented
        aria-label={t("models.route.splitBy", "How requests are drawn")}
        fullWidth
        disabled={ctx.readOnly}
        value={step.by}
        onValueChange={(v) => set((s) => ({ ...s, by: v === "caller" || v === "header" ? v : "request" }))}
        options={[
          { value: "request", label: t("models.route.perRequest", "Per request") },
          { value: "caller", label: t("models.route.perCaller", "Per caller") },
          { value: "header", label: t("models.route.byHeader", "By header") },
        ]}
      />
      <Text variant="small" tone="secondary">
        {step.by === "caller"
          ? t("models.route.perCallerHint", "Each key, member or service account stays on one branch, for A/B tests.")
          : step.by === "header"
            ? t("models.route.byHeaderHint", "Each value of the header stays on one branch, such as one per end user.")
            : t("models.route.perRequestHint", "Every request is drawn anew.")}
      </Text>
      {step.by === "header" && (
        <Input
          label={t("models.route.splitHeader", "Header")}
          description={t("models.route.splitHeaderHint", "Requests without it are drawn anew.")}
          placeholder={SPLIT_HEADER_EXAMPLE}
          value={step.header}
          disabled={ctx.readOnly}
          error={fieldError(ctx, step.id, "header") ?? (headerIssue ? headerHint(headerIssue) : undefined)}
          onChange={(e) => set((s) => ({ ...s, header: e.target.value.toLowerCase() }), `header:${step.id}`)}
        />
      )}
      {step.branches.map((b, i) => (
        <div key={b.id} className="flex items-end gap-8">
          <Input
            label={t("models.route.branchN", "Branch {n}: {name}", { n: formatNumber(i + 1), name: ctx.stepName(b.step) })}
            inputMode="numeric"
            className="min-w-0 flex-1"
            disabled={ctx.readOnly}
            value={String(b.weight)}
            suffix="%"
            onChange={(e) => {
              const text = e.target.value.replace(/[^\d]/g, "").slice(0, 2);
              set((s) => ({ ...s, branches: s.branches.map((x) => (x.id === b.id ? { ...x, weight: text === "" ? 0 : Number(text) } : x)) }), `weight:${b.id}`);
            }}
          />
          {!ctx.readOnly && step.branches.length > 2 && (
            <Button
              size="sm"
              icon={icons.close}
              variant="ghost"
              aria-label={t("models.route.removeBranchN", "Remove branch {n}", { n: formatNumber(i + 1) })}
              onClick={() => ctx.onRemove(b.step.id, { kind: "branch" })}
            />
          )}
        </div>
      ))}
      <KeyValue
        items={[
          {
            label: t("models.route.total", "Total"),
            value: total === 100 ? t("models.route.totalOk", "100%") : t("models.route.totalOff", "{total}%, not 100%", { total: formatNumber(total) }),
          },
        ]}
      />
      {!ctx.readOnly && (
        <div className="flex flex-wrap gap-8">
          {step.branches.length < MAX_BRANCHES && (
            <Button
              variant="secondary"
              leadingIcon={icons.add}
              onClick={() => set((s) => ({ ...s, branches: shareEvenly([...s.branches, { id: freshId("b"), weight: 0, step: emptyModel() }]) }))}
            >
              {t("models.route.addBranch", "Add branch")}
            </Button>
          )}
          {total !== 100 && (
            <Button variant="secondary" onClick={() => set((s) => ({ ...s, branches: shareEvenly(s.branches) }))}>
              {t("models.route.evenOut", "Share evenly")}
            </Button>
          )}
        </div>
      )}
    </FlowWorkspace.Panel>
  );
}

const SAMPLED: ReadonlySet<BestBy> = new Set(["latency", "throughput"]);

export function BestPanel({ ctx, step }: { ctx: InspectorContext; step: DraftBest }) {
  const set = (change: (s: DraftBest) => DraftBest) => update(ctx, step, change);
  const numbers = ctx.numbers.get(step.id);
  const current = numbers?.by === step.by ? numbers : undefined;
  const sampled = SAMPLED.has(step.by);
  return (
    <FlowWorkspace.Panel
      title={kindLabel.best()}
      description={t("models.route.bestHint", "Sends each request down the branch that is best right now.")}
      actions={<StepActions ctx={ctx} step={step} />}
    >
      <StepProblems ctx={ctx} id={step.id} />
      <Select
        label={t("models.route.bestBy", "Choose by")}
        description={byHint[step.by]()}
        disabled={ctx.readOnly}
        value={step.by}
        onValueChange={(v: string) => set((s) => ({ ...s, by: v as BestBy }))}
        options={BEST_BY.map((by) => ({ value: by, label: byLabel[by]() }))}
      />
      {sampled && current?.measured === false && (
        <Banner tone="warning">{t("models.route.best.unmeasured", "Measurements can't be read now; requests take the branches in order.")}</Banner>
      )}
      <KeyValue
        items={step.branches.map((b, i) => ({
          label: t("models.route.branchN", "Branch {n}: {name}", { n: formatNumber(i + 1), name: ctx.stepName(b.step) }),
          value: (
            <span className="flex items-center gap-8">
              <Text variant="small">
                {current?.branches[i]
                  ? bestNumber(step.by, current.branches[i])
                  : ctx.numbersShown
                    ? bestValue(step.by, null)
                    : t("models.route.best.afterSave", "Shown once the route is valid")}
              </Text>
              {!ctx.readOnly && step.branches.length > 2 && (
                <Button
                  size="sm"
                  icon={icons.close}
                  variant="ghost"
                  aria-label={t("models.route.removeBranchN", "Remove branch {n}", { n: formatNumber(i + 1) })}
                  onClick={() => ctx.onRemove(b.step.id, { kind: "branch" })}
                />
              )}
            </span>
          ),
        }))}
      />
      {step.by === "cost" && (
        <Text variant="small" tone="secondary">
          {t("models.route.best.forCost", "For a request of {count} input tokens, as set on the Test tab, and the output these models usually write.", {
            count: formatNumber(ctx.numbersFor.tokens),
          })}
        </Text>
      )}
      {sampled && (
        <Text variant="small" tone="secondary">
          {ctx.numbersFor.streamed
            ? t("models.route.best.forStreamed", "For streamed requests, as set on the Test tab.")
            : t("models.route.best.forWhole", "For requests that aren't streamed, as set on the Test tab.")}{" "}
          {t("models.route.best.exploreHint", "A branch with under 5 recent requests gets a small share of requests so it is measured.")}
        </Text>
      )}
      <CheckboxGroup
        aria-label={t("models.route.nextBranchWhen", "Tries the next branch when")}
        value={step.fall_back_on}
        disabled={ctx.readOnly}
        onValueChange={(v) => set((s) => ({ ...s, fall_back_on: FAILURES.filter((f) => v.includes(f)) }))}
      >
        <Text variant="small" weight="medium">
          {t("models.route.nextBranchWhen", "Tries the next branch when")}
        </Text>
        {FAILURES.map((f: RouteFailure) => (
          <Checkbox key={f} value={f} label={failureLabel[f]()} description={failureHint[f]()} disabled={ctx.readOnly} />
        ))}
      </CheckboxGroup>
      {!ctx.readOnly && (
        <div className="flex flex-wrap gap-8">
          {step.branches.length < MAX_BRANCHES && (
            <Button
              variant="secondary"
              leadingIcon={icons.add}
              onClick={() => set((s) => ({ ...s, branches: [...s.branches, { id: freshId("b"), step: emptyModel() }] }))}
            >
              {t("models.route.addBranch", "Add branch")}
            </Button>
          )}
          {!step.fallback && (
            <Button variant="secondary" leadingIcon={icons.add} onClick={() => ctx.onAddFallback(step.id)}>
              {t("models.route.addFallbackModel", "Add a fallback model")}
            </Button>
          )}
        </div>
      )}
    </FlowWorkspace.Panel>
  );
}

const digits = (text: string, most: number) => text.replace(/[^\d]/g, "").slice(0, most);

export function ClassifyPanel({ ctx, step }: { ctx: InspectorContext; step: DraftClassify }) {
  const set = (change: (s: DraftClassify) => DraftClassify, coalesce?: string) => update(ctx, step, change, coalesce);
  const setLabel = (id: string, change: Partial<DraftClassify["branches"][number]>, coalesce?: string) =>
    set((s) => ({ ...s, branches: s.branches.map((b) => (b.id === id ? { ...b, ...change } : b)) }), coalesce);
  const chosen = step.model ? ctx.options.find((o) => o.value === step.model) : undefined;
  const deciders = chosen && !ctx.deciders.some((o) => o.value === chosen.value) ? [...ctx.deciders, chosen] : ctx.deciders;
  const names = step.branches.map((b) => b.label.trim());
  const timeoutOff = step.timeout_ms < CLASSIFY_TIMEOUT.min || step.timeout_ms > CLASSIFY_TIMEOUT.max;
  const tokensOff = step.max_input_tokens < CLASSIFY_TOKENS.min || step.max_input_tokens > CLASSIFY_TOKENS.max;
  return (
    <FlowWorkspace.Panel
      title={kindLabel.classify()}
      description={t("models.route.classifyHint", "Asks a decision model which label fits each request and takes that label's branch.")}
      actions={<StepActions ctx={ctx} step={step} />}
    >
      <StepProblems ctx={ctx} id={step.id} />
      {ctx.deciders.length === 0 && (
        <Banner tone="info">
          {t("models.route.classify.noDeciders", "No model in this project answers choice questions; add a decision model on the Models tab.")}
        </Banner>
      )}
      <ModelPicker
        label={t("models.route.classify.model", "Decision model")}
        appearance="default"
        size="md"
        fullWidth
        placeholder={t("models.route.classify.chooseModel", "Choose a decision model")}
        value={step.model}
        onValueChange={(model: string) => set((s) => ({ ...s, model }))}
        options={deciders}
        providers={ctx.providers}
        disabled={ctx.readOnly}
        description={t("models.route.classify.modelHint", "Each request that passes costs one short decision request.")}
        error={fieldError(ctx, step.id, "model")}
      />
      {step.branches.map((b, i) => {
        const named = b.label.trim() ? labelProblem(b.label, names.slice(0, i)) : undefined;
        const described = [...b.description.trim()].length > MAX_DESCRIPTION;
        const off = b.min_probability !== null && (b.min_probability < 1 || b.min_probability > 99);
        return (
          <section key={b.id} aria-labelledby={`${b.id}-label`} className="flex flex-col gap-8">
            <div className="flex items-center justify-between gap-8">
              <Text id={`${b.id}-label`} variant="small" weight="medium">
                {t("models.route.classify.labelN", "Label {n}: {name}", { n: formatNumber(i + 1), name: ctx.stepName(b.step) })}
              </Text>
              {!ctx.readOnly && step.branches.length > MIN_BRANCHES && (
                <Button
                  icon={icons.close}
                  size="xs"
                  variant="ghost"
                  aria-label={t("models.route.classify.removeLabel", "Remove label {n}", { n: formatNumber(i + 1) })}
                  onClick={() => ctx.onRemove(b.step.id, { kind: "branch" })}
                />
              )}
            </div>
            <div className="grid grid-cols-2 gap-8">
              <Input
                label={t("models.route.classify.labelName", "Name")}
                placeholder={t("models.route.classify.labelExample", "simple")}
                maxLength={MAX_LABEL}
                value={b.label}
                disabled={ctx.readOnly}
                error={named ? problemLabel(named) : undefined}
                onChange={(e) => setLabel(b.id, { label: e.target.value.toLowerCase().replace(/\s/g, "-") }, `label:${b.id}`)}
              />
              <Input
                label={t("models.route.classify.minProbability", "Least probability")}
                optional
                inputMode="numeric"
                suffix="%"
                placeholder={t("models.route.classify.anyProbability", "Any")}
                value={b.min_probability === null ? "" : String(b.min_probability)}
                disabled={ctx.readOnly}
                error={off ? t("models.route.classify.probabilityRange", "Enter 1 to 99.") : undefined}
                onChange={(e) => {
                  const text = digits(e.target.value, 2);
                  setLabel(b.id, { min_probability: text === "" ? null : Number(text) }, `probability:${b.id}`);
                }}
              />
            </div>
            <Textarea
              label={t("models.route.classify.description", "Requests that fit it")}
              rows={2}
              maxRows={6}
              placeholder={t("models.route.classify.descriptionExample", "Short questions and small edits that a small model answers well.")}
              value={b.description}
              disabled={ctx.readOnly}
              error={
                described ? t("models.route.classify.descriptionLong", "Keep it to 300 characters.") : (fieldError(ctx, step.id, `branches.${i}`) ?? undefined)
              }
              onChange={(e) => setLabel(b.id, { description: e.target.value }, `description:${b.id}`)}
            />
          </section>
        );
      })}
      {!ctx.readOnly && step.branches.length < MAX_LABELS && (
        <Button variant="secondary" leadingIcon={icons.add} onClick={() => set((s) => ({ ...s, branches: [...s.branches, blankLabel()] }))}>
          {t("models.route.classify.addLabel", "Add label")}
        </Button>
      )}
      <Text variant="small" tone="secondary">
        {t(
          "models.route.classify.elseHint",
          "A request takes Else when no label fits surely enough, or when the model can't answer in time; a least probability makes a label stricter.",
        )}
      </Text>
      <Select
        label={t("models.route.classify.reads", "Reads")}
        description={readsHint[step.reads]()}
        fullWidth
        disabled={ctx.readOnly}
        value={step.reads}
        onValueChange={(v: string) => set((s) => ({ ...s, reads: v as DraftClassify["reads"] }))}
        options={READS.map((r) => ({ value: r, label: readsLabel[r]() }))}
      />
      <Checkbox
        label={t("models.route.classify.system", "Also read the system prompt")}
        description={t("models.route.classify.systemHint", "For apps whose system prompt says what the user is doing.")}
        checked={step.system}
        disabled={ctx.readOnly}
        onCheckedChange={(system: boolean) => set((s) => ({ ...s, system }))}
      />
      <Collapsible flush title={t("models.route.classify.more", "Question and limits")}>
        <div className="flex flex-col gap-16">
          <Textarea
            label={t("models.route.classify.question", "Question")}
            description={t("models.route.classify.questionHint", "What the decision model is asked; empty asks the question shown.")}
            optional
            rows={2}
            placeholder={DEFAULT_QUESTION}
            value={step.question}
            disabled={ctx.readOnly}
            error={
              fieldError(ctx, step.id, "question") ??
              ([...step.question.trim()].length > MAX_QUESTION ? t("models.route.classify.questionLong", "Keep it to 500 characters.") : undefined)
            }
            onChange={(e) => set((s) => ({ ...s, question: e.target.value }), `question:${step.id}`)}
          />
          <Input
            label={t("models.route.classify.timeout", "Wait for the label")}
            description={t("models.route.classify.timeoutHint", "After this, the request takes Else and goes on.")}
            inputMode="numeric"
            suffix={t("models.route.classify.ms", "ms")}
            value={String(step.timeout_ms)}
            disabled={ctx.readOnly}
            error={fieldError(ctx, step.id, "timeout_ms") ?? (timeoutOff ? t("models.route.classify.timeoutRange", "Enter 100 to 10,000 ms.") : undefined)}
            onChange={(e) => {
              const text = digits(e.target.value, 5);
              set((s) => ({ ...s, timeout_ms: text === "" ? 0 : Number(text) }), `wait:${step.id}`);
            }}
          />
          <Input
            label={t("models.route.classify.tokens", "Most text read, in tokens")}
            description={t("models.route.classify.tokensHint", "A longer text keeps its start and its end.")}
            inputMode="numeric"
            value={String(step.max_input_tokens)}
            disabled={ctx.readOnly}
            error={
              fieldError(ctx, step.id, "max_input_tokens") ?? (tokensOff ? t("models.route.classify.tokensRange", "Enter 100 to 32,000 tokens.") : undefined)
            }
            onChange={(e) => {
              const text = digits(e.target.value, 5);
              set((s) => ({ ...s, max_input_tokens: text === "" ? 0 : Number(text) }), `tokens:${step.id}`);
            }}
          />
        </div>
      </Collapsible>
      <Text variant="small" tone="secondary">
        {t("models.route.classify.cacheHint", "A request with the same text reuses its label for a while without asking again.")}
      </Text>
    </FlowWorkspace.Panel>
  );
}

export function AliasPanel({
  name,
  onName,
  nameError,
  readOnly,
  shadows,
  problems,
  templates,
}: {
  name: string;
  onName: (name: string) => void;
  nameError: string | undefined;
  readOnly: boolean;
  shadows: boolean;
  problems: number;
  templates?: { value: Template | null; onPick: (template: Template) => void } | undefined;
}) {
  const shown = name.trim() || t("models.alias.nameExample", "fast");
  const base = `${useModelApiOrigin()}/v1`;
  const tabs = [
    {
      label: SNIPPETS.curl,
      lang: "bash" as const,
      code: `curl ${base}/chat/completions \\\n  -H "Authorization: Bearer $KAESO_API_KEY" \\\n  -H "Content-Type: application/json" \\\n  -d '{"model": "${shown}", "messages": [{"role": "user", "content": "Hello"}]}'`,
    },
    {
      label: SNIPPETS.python,
      lang: "python" as const,
      code: `from openai import OpenAI\n\nclient = OpenAI(base_url="${base}")\nreply = client.chat.completions.create(\n    model="${shown}",\n    messages=[{"role": "user", "content": "Hello"}],\n)`,
    },
    {
      label: SNIPPETS.ts,
      lang: "ts" as const,
      code: `import OpenAI from "openai";\n\nconst client = new OpenAI({ baseURL: "${base}" });\nconst reply = await client.chat.completions.create({\n  model: "${shown}",\n  messages: [{ role: "user", content: "Hello" }],\n});`,
    },
  ];
  return (
    <FlowWorkspace.Panel
      title={t("models.route.alias", "Alias")}
      description={t("models.route.aliasHint", "Apps send its name as model, and the route picks the model that answers.")}
    >
      <Input
        label={t("common.name", "Name")}
        value={name}
        disabled={readOnly}
        maxLength={200}
        placeholder={t("models.alias.nameExample", "fast")}
        error={nameError}
        onChange={(e) => onName(e.target.value)}
      />
      {shadows && name.trim() && (
        <Banner tone="warning">
          <CodeText text={t("models.alias.shadows", "Apps that send `{name}` get this alias, not the model with the same name.", { name: name.trim() })} />
        </Banner>
      )}
      {templates && (
        <Select
          label={t("models.route.startFrom", "Start from")}
          fullWidth
          value={templates.value}
          placeholder={t("models.route.ownRoute", "Your own route")}
          onValueChange={(v: string) => templates.onPick(v as Template)}
          options={TEMPLATES.map((x) => ({ value: x, label: templateLabel[x](), description: templateHint[x]() }))}
        />
      )}
      {problems > 0 && (
        <Banner tone="warning">
          {t("models.route.problemCount", "{count, plural, one {# step needs} other {# steps need}} a fix before you can save.", { count: problems })}
        </Banner>
      )}
      <div className="flex flex-col gap-8">
        <Text variant="small" weight="medium">
          {t("models.route.callIt", "Call it")}
        </Text>
        <Text variant="small" tone="secondary">
          {tRich("models.route.callItHint", "Any app format works; send the alias as {field}.", { field: <Code>{MODEL_FIELD}</Code> })}
        </Text>
        <CodeBlock tabs={tabs} collapseAfter={0} wrap="phone" />
      </div>
    </FlowWorkspace.Panel>
  );
}
