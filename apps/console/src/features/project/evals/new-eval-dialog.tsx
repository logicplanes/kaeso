import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { AlertDialog, Button, Dialog, Input, NumberInput, Select, Text, Textarea, icons } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import { ModelPicker } from "@logicplanes/kaeso-ui/playground";
import { api, data } from "~/api/client";
import { isApiError } from "~/api/errors";
import { fieldError } from "~/api/field-error";
import type { EvalCreate, EvalView } from "~/api/generated/types";
import { datasetsQuery } from "~/api/queries/datasets";
import { evalsKey } from "~/api/queries/evals";
import { catalogueQuery } from "~/api/queries/models";
import { promptsQuery } from "~/api/queries/prompts";
import { useApiMutation } from "~/auth/mutation";
import { useOrgPrices } from "~/kaeso/org-prices";
import { shownCost } from "~/format/currency";
import { t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";
import { common } from "~/i18n/common";
import { catalogueModelOption } from "~/kaeso/model-options";
import { useModelPickerProviders } from "~/kaeso/providers";
import { toast } from "~/shell/toast";
import { versionName } from "../prompts/text";
import { SCORER_TYPES, type ScorerType, isFree, scorerName } from "./text";

type CandidateDraft = { model: string; prompt: string; version: string };
type ScorerDraft = { type: ScorerType; text: string; pattern: string; schema: string; model: string; rubric: string; threshold: string };

// The Prompt field's own choice for "no library prompt"; an empty value would read as nothing chosen.
const NONE = "none";
const PRODUCTION = "production";
// From this many calls, Start asks once more: such a run takes long and may cost a lot.
const LARGE_RUN = 1000;

const freshCandidate = (): CandidateDraft => ({ model: "", prompt: NONE, version: PRODUCTION });
const freshScorer = (type: ScorerType = "exact_match"): ScorerDraft => ({ type, text: "", pattern: "", schema: "", model: "", rubric: "", threshold: "" });

/** A scorer as the API takes it; `undefined` when a field it needs is missing or isn't read. */
export function scorerBody(s: ScorerDraft, modelName: (id: string) => string): Record<string, unknown> | undefined {
  const threshold = s.threshold.trim() === "" ? undefined : Number(s.threshold);
  if (threshold !== undefined && Number.isNaN(threshold)) return undefined;
  const base = { type: s.type, ...(threshold !== undefined ? { threshold } : {}) };
  switch (s.type) {
    case "contains":
      return { ...base, ...(s.text ? { text: s.text } : {}) };
    case "regex":
      return s.pattern ? { ...base, pattern: s.pattern } : undefined;
    case "json_schema":
      try {
        return { ...base, schema: JSON.parse(s.schema) as unknown };
      } catch {
        return undefined;
      }
    case "judge":
      return s.model && s.rubric.trim() ? { ...base, model: modelName(s.model), rubric: s.rubric.trim() } : undefined;
    default:
      return base;
  }
}

export function NewEvalDialog({
  org,
  project,
  dataset: firstDataset,
  open,
  onClose,
}: {
  org: string;
  project: string;
  dataset: string | undefined;
  open: boolean;
  onClose: (created?: string) => void;
}) {
  const datasets = useQuery(datasetsQuery(org, project));
  const prompts = useQuery(promptsQuery(org, project));
  const catalogue = useQuery(catalogueQuery(org, project));
  const prices = useOrgPrices(org);
  const usable = (datasets.data ?? []).filter((d) => !d.archived_at && d.item_count > 0);
  const [name, setName] = useState("");
  const [picked, setPicked] = useState<string | undefined>(firstDataset);
  const [candidates, setCandidates] = useState<CandidateDraft[]>([freshCandidate()]);
  const [scorers, setScorers] = useState<ScorerDraft[]>([freshScorer()]);
  const [concurrency, setConcurrency] = useState("4");
  const unsaved = useEdited([name, picked, candidates, scorers, concurrency]);
  const dataset = picked ?? usable[0]?.id;
  const models = useMemo(() => catalogue.data ?? [], [catalogue.data]);
  const options = useMemo(() => models.map((m) => catalogueModelOption(m, prices)), [models, prices]);
  const providers = useModelPickerProviders(
    org,
    useMemo(() => [...new Set(models.map((m) => m.provider))], [models]),
  );
  const modelName = (id: string) => {
    const m = models.find((x) => x.id === id);
    return m ? `${m.provider}/${m.model_id}` : id;
  };
  const activePrompts = (prompts.data ?? []).filter((p) => !p.archived_at && p.latest_version > 0);

  const scorerBodies = scorers.map((s) => scorerBody(s, modelName));
  const body: EvalCreate | undefined =
    dataset && candidates.every((c) => c.model) && scorerBodies.every((s) => s !== undefined)
      ? {
          name: name.trim(),
          dataset_id: dataset,
          candidates: candidates.map((c) => ({
            model: modelName(c.model),
            ...(c.prompt !== NONE ? { prompt: c.prompt, ...(c.version !== PRODUCTION ? { prompt_version: Number(c.version) } : {}) } : {}),
          })),
          scorers: scorerBodies as Record<string, unknown>[],
          concurrency: Number(concurrency),
        }
      : undefined;
  const { name: _name, concurrency: _concurrency, ...estimated } = body ?? { name: "", concurrency: 0 };
  const estimate = useQuery({
    queryKey: ["orgs", org, "projects", project, "evals", "estimate", estimated],
    queryFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/evals/estimate", {
          params: { path: { org, project } },
          body: estimated as Omit<EvalCreate, "name" | "concurrency">,
        }),
      ),
    enabled: !!body,
    retry: false,
    meta: { quiet: true },
  });
  // What the eval itself has wrong is said where the estimate stands; no estimate for any other reason is no news.
  const unknown = estimate.isError && !(isApiError(estimate.error) && estimate.error.type === "invalid_request");

  const start = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/evals", {
          params: { path: { org, project } },
          body: body as EvalCreate,
        }),
      ),
    invalidates: [evalsKey(org, project)],
    onSuccess: (e: EvalView) => {
      toast(t("project.evals.started", "Eval {name} started", { name: e.name }));
      onClose(e.id);
    },
  });
  const err = (param: string) => fieldError(start.error, param);
  const reason = !name.trim()
    ? t("project.evals.giveName", "Give it a name")
    : !dataset
      ? t("project.evals.needDataset", "Add a dataset with items first")
      : !body
        ? t("project.evals.finish", "Choose every model and fill in every scorer")
        : undefined;
  const setCandidate = (i: number, c: Partial<CandidateDraft>) => setCandidates(candidates.map((x, j) => (j === i ? { ...x, ...c } : x)));
  const setScorer = (i: number, s: Partial<ScorerDraft>) => setScorers(scorers.map((x, j) => (j === i ? { ...x, ...s } : x)));
  const shown = estimate.data && shownCost(estimate.data);
  const [confirming, setConfirming] = useState(false);
  const large = !!estimate.data && estimate.data.calls >= LARGE_RUN;
  const go = () => {
    if (reason) return;
    if (large) setConfirming(true);
    else start.mutate();
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      busy={start.isPending}
      size="lg"
      title={t("project.evals.create", "Create eval")}
      description={t("project.evals.addHint", "Each item goes to each candidate as you, counted against your limits and budgets.")}
      onSubmit={go}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button variant="primary" disabled={!!reason} {...(reason ? { disabledReason: reason } : {})} loading={start.isPending} onClick={go}>
            {t("project.evals.start", "Start eval")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        <Input label={common.name()} value={name} onChange={(e) => setName(e.target.value)} error={err("name")} maxLength={100} autoFocus autoComplete="off" />
        <Select
          fullWidth
          label={t("project.evals.dataset", "Dataset")}
          placeholder={t("project.evals.noDatasets", "No dataset with items")}
          options={usable.map((d) => ({
            value: d.id,
            label: t("project.evals.datasetOption", "{name} ({count} items)", { name: d.name, count: d.item_count }),
          }))}
          value={dataset ?? ""}
          onValueChange={(v) => setPicked(v)}
          error={err("dataset_id")}
        />
        <div className="mt-8 flex flex-col gap-16">
          <Text as="h3" variant="body-lg" weight="semibold">
            {t("project.evals.candidates", "Candidates")}
          </Text>
          {candidates.map((c, i) => {
            const prompt = activePrompts.find((p) => p.id === c.prompt);
            const production = prompt?.labels.find((l) => l.label === PRODUCTION)?.version;
            return (
              <div key={i} className="flex flex-col gap-8">
                <div className="flex items-end gap-8">
                  <ModelPicker
                    className="min-w-0 flex-1"
                    label={t("project.evals.candidate", "Candidate {n}", { n: i + 1 })}
                    appearance="default"
                    size="md"
                    fullWidth
                    placeholder={t("project.evals.chooseModel", "Choose a model")}
                    value={c.model}
                    onValueChange={(model: string) => setCandidate(i, { model })}
                    options={options}
                    providers={providers}
                    error={err(`candidates[${i}].model`)}
                  />
                  <Button
                    variant="ghost"
                    icon={icons.delete}
                    aria-label={t("project.evals.removeCandidate", "Remove candidate {n}", { n: i + 1 })}
                    disabled={candidates.length === 1}
                    {...(candidates.length === 1 ? { disabledReason: t("project.evals.oneCandidate", "An eval needs one candidate") } : {})}
                    onClick={() => setCandidates(candidates.filter((_, j) => j !== i))}
                  />
                </div>
                <div className="grid grid-cols-1 gap-8 sm:grid-cols-2">
                  <Select
                    fullWidth
                    label={t("project.evals.prompt", "Prompt")}
                    options={[
                      { value: NONE, label: t("project.evals.noPrompt", "None: the item's own messages") },
                      ...activePrompts.map((p) => ({ value: p.id, label: p.name })),
                    ]}
                    value={c.prompt}
                    onValueChange={(v) => setCandidate(i, { prompt: v, version: PRODUCTION })}
                    error={err(`candidates[${i}].prompt`)}
                  />
                  {prompt && (
                    <Select
                      fullWidth
                      label={t("project.evals.version", "Version")}
                      options={[
                        ...(production
                          ? [{ value: PRODUCTION, label: t("project.evals.production", "Production ({version})", { version: versionName(production) }) }]
                          : []),
                        ...Array.from({ length: prompt.latest_version }, (_, k) => prompt.latest_version - k).map((v) => ({
                          value: String(v),
                          label: versionName(v),
                        })),
                      ]}
                      value={c.version === PRODUCTION && !production ? String(prompt.latest_version) : c.version}
                      onValueChange={(v) => setCandidate(i, { version: v })}
                      error={err(`candidates[${i}].prompt_version`)}
                    />
                  )}
                </div>
              </div>
            );
          })}
          <div>
            <Button
              size="sm"
              leadingIcon={icons.add}
              disabled={candidates.length >= 8}
              {...(candidates.length >= 8 ? { disabledReason: t("project.evals.eightCandidates", "An eval compares at most 8 candidates") } : {})}
              onClick={() => setCandidates([...candidates, freshCandidate()])}
            >
              {t("project.evals.addCandidate", "Add candidate")}
            </Button>
          </div>
          {err("candidates") && <Text tone="danger">{err("candidates")}</Text>}
        </div>
        <div className="mt-8 flex flex-col gap-16">
          <Text as="h3" variant="body-lg" weight="semibold">
            {t("project.evals.scorers", "Scorers")}
          </Text>
          {scorers.map((s, i) => (
            <div key={i} className="flex flex-col gap-8">
              <div className="grid grid-cols-[minmax(0,1fr)_auto] items-end gap-x-8 gap-y-12 sm:grid-cols-[minmax(0,1fr)_120px_auto]">
                <Select
                  fullWidth
                  label={t("project.evals.scorerN", "Scorer {n}", { n: i + 1 })}
                  options={SCORER_TYPES.map((type) => ({ value: type, label: scorerName(type) }))}
                  value={s.type}
                  onValueChange={(v) => setScorer(i, { type: v as ScorerType })}
                />
                <NumberInput
                  className="col-span-2 sm:col-span-1"
                  label={t("project.evals.threshold", "Passes at")}
                  hideStepper
                  min="0"
                  step="0.1"
                  placeholder={formatNumber(s.type === "judge" ? 0.5 : 1)}
                  value={s.threshold}
                  onValueChange={(threshold) => setScorer(i, { threshold })}
                  error={err(`scorers[${i}].threshold`)}
                />
                <Button
                  className="col-start-2 row-start-1 sm:col-start-3"
                  variant="ghost"
                  icon={icons.delete}
                  aria-label={t("project.evals.removeScorer", "Remove scorer {n}", { n: i + 1 })}
                  onClick={() => setScorers(scorers.filter((_, j) => j !== i))}
                />
              </div>
              {s.type === "contains" && (
                <Input
                  label={t("project.evals.containsText", "Text")}
                  placeholder={t("project.evals.containsPlaceholder", "The item's expected reply")}
                  value={s.text}
                  onChange={(e) => setScorer(i, { text: e.target.value })}
                  error={err(`scorers[${i}].text`)}
                />
              )}
              {s.type === "regex" && (
                <Input
                  label={t("project.evals.pattern", "Pattern")}
                  value={s.pattern}
                  onChange={(e) => setScorer(i, { pattern: e.target.value })}
                  error={err(`scorers[${i}].pattern`)}
                  spellCheck={false}
                />
              )}
              {s.type === "json_schema" && (
                <Textarea
                  label={t("project.evals.schema", "JSON Schema")}
                  value={s.schema}
                  onChange={(e) => setScorer(i, { schema: e.target.value })}
                  error={err(`scorers[${i}].schema`)}
                  mono
                />
              )}
              {s.type === "judge" && (
                <>
                  <ModelPicker
                    label={t("project.evals.judgeModel", "Model that judges")}
                    appearance="default"
                    size="md"
                    fullWidth
                    placeholder={t("project.evals.chooseModel", "Choose a model")}
                    value={s.model}
                    onValueChange={(model: string) => setScorer(i, { model })}
                    options={options}
                    providers={providers}
                    error={err(`scorers[${i}].model`)}
                  />
                  <Textarea
                    label={t("project.evals.rubric", "Rubric")}
                    placeholder={t("project.evals.rubricPlaceholder", "What a good reply does, such as: answers in one friendly sentence")}
                    value={s.rubric}
                    onChange={(e) => setScorer(i, { rubric: e.target.value })}
                    error={err(`scorers[${i}].rubric`)}
                  />
                </>
              )}
            </div>
          ))}
          <div>
            <Button
              size="sm"
              leadingIcon={icons.add}
              disabled={scorers.length >= 16}
              {...(scorers.length >= 16 ? { disabledReason: t("project.evals.sixteenScorers", "An eval has at most 16 scorers") } : {})}
              onClick={() => setScorers([...scorers, freshScorer("contains")])}
            >
              {t("project.evals.addScorer", "Add scorer")}
            </Button>
          </div>
        </div>
        <NumberInput
          label={t("project.evals.concurrency", "Calls at once")}
          description={t("project.evals.concurrencyHint", "From 1 to 16; more finishes sooner and reaches rate limits sooner.")}
          integer
          min="1"
          max="16"
          value={concurrency}
          onValueChange={setConcurrency}
          error={err("concurrency")}
        />
        {body && !unknown && (
          <Text tone={estimate.isError ? "danger" : "secondary"}>
            {estimate.isError
              ? estimate.error.message
              : shown
                ? isFree(shown.amount, estimate.data.complete)
                  ? t("project.evals.estimateFree", "Free for {calls, plural, one {# call} other {# calls}}; every model's price is zero", {
                      calls: estimate.data.calls,
                    })
                  : estimate.data.complete
                    ? t("project.evals.estimate", "About {cost} for {calls, plural, one {# call} other {# calls}}", {
                        cost: shown.money.cost(shown.amount),
                        calls: estimate.data.calls,
                      })
                    : t("project.evals.estimateAtLeast", "At least {cost} for {calls, plural, one {# call} other {# calls}}; some models have no price", {
                        cost: shown.money.cost(shown.amount),
                        calls: estimate.data.calls,
                      })
                : t("project.evals.estimating", "Estimating the cost…")}
          </Text>
        )}
      </div>
      {large && shown && (
        <AlertDialog
          open={confirming}
          onOpenChange={setConfirming}
          tone="warning"
          title={t("project.evals.largeTitle", "Send {calls, plural, one {# call} other {# calls}}?", { calls: estimate.data.calls })}
          description={
            isFree(shown.amount, estimate.data.complete)
              ? t("project.evals.largeFree", "The models are free, but every call counts against your limits; you can cancel it while it runs.")
              : estimate.data.complete
                ? t("project.evals.largeCost", "It may cost about {cost}; you can cancel it while it runs, and answered calls stay charged.", {
                    cost: shown.money.cost(shown.amount),
                  })
                : t("project.evals.largeAtLeast", "It costs at least {cost}, as some models have no price; you can cancel it while it runs.", {
                    cost: shown.money.cost(shown.amount),
                  })
          }
          confirmLabel={t("project.evals.start", "Start eval")}
          loading={start.isPending}
          onConfirm={() => start.mutate()}
        />
      )}
    </Dialog>
  );
}
