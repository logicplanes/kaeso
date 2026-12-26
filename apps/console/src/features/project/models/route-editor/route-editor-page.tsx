import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AlertDialog, AppFrame, Button, DialogScope, Empty, Loader, Menu, PageHeader, Tabs, icons } from "@logicplanes/kaeso-ui";
import { FlowCanvas, FlowWorkspace } from "@logicplanes/kaeso-ui/flow-canvas";
import { formatDuration } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { AliasView, CatalogueModelView, RouteStep, UnreadableAliasView } from "~/api/generated/types";
import { allKeysQuery } from "~/api/queries/keys";
import { projectMembersQuery, serviceAccountsQuery } from "~/api/queries/members";
import { aliasListQuery, aliasQuery, aliasesQuery, catalogueQuery } from "~/api/queries/models";
import { projectQuery } from "~/api/queries/projects";
import { projectCatalogue } from "~/api/queries/invalidation";
import { useApiMutation } from "~/auth/mutation";
import { useRequestLogs, useSession } from "~/auth/session";
import { useProjectRights } from "~/auth/rights";
import { useNeedsRight } from "~/auth/needs-right";
import { LoadFailed } from "~/features/org/load-failed";
import { catalogueModelOption } from "~/kaeso/model-options";
import { useOrgPrices } from "~/kaeso/org-prices";
import { useModelPickerProviders, useProviders } from "~/kaeso/providers";
import { toast } from "~/shell/toast";
import { useLeaveQuestion } from "~/kaeso/unsaved";
import { useBar, useBelowDesktop } from "~/shell/use-phone";
import { usePageTitle } from "~/shell/title";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { DeleteAliasDialog } from "../delete-alias-dialog";
import {
  add,
  classifyFits,
  defaultRemoval,
  edgeId,
  emptyModel,
  find,
  fromRoute,
  map,
  move,
  moves,
  parentEdge,
  parseEdge,
  problems as findProblems,
  remove,
  removals,
  sameRoute,
  stepAt,
  swapBranches,
  template,
  toRoute,
  walk,
  type DraftStep,
  type Move,
  type Removal,
  type StepKind,
  type Template,
} from "./draft";
import { useHistory } from "./history";
import { AliasPanel, BestPanel, ClassifyPanel, ConditionPanel, ModelPanel, SplitPanel, type FieldErrors, type InspectorContext } from "./inspector";
import { moveLabel, templateLabels, type Names } from "./labels";
import { RouteChangesDialog, RouteJsonDialog } from "./route-json";
import { pathIds, toneOf, useRouteSend, type Walked } from "./send";
import { TestPanel, asSent, firstRequest, sentHeaders, useBestNumbers, useTrace, type TestMode, type TestRequest } from "./test-panel";
import { START, canvasTree, stepName, type Outcome } from "./tree";
import { AliasAuditLog, type Version } from "./audit";

type Doc = { name: string; root: DraftStep };
type Tab = "editor" | "test" | "audit";

const KIND_ICON = { model: icons.model, condition: icons.condition, split: icons.split, best: icons.limit, classify: icons.classify } as const;
const KINDS = ["model", "condition", "split", "best", "classify"] as const;
type Saved = { id: string; name: string; route: RouteStep };

function outcome(w: Walked): Outcome {
  if (w.status === null) return { tone: "neutral", label: t("models.route.sent.skipped", "Skipped") };
  if (w.ms === null) return { tone: toneOf(w.status), label: String(w.status) };
  return {
    tone: toneOf(w.status),
    label: t("models.route.sent.statusAfter", "{status} after {duration}", { status: String(w.status), duration: formatDuration(w.ms) }),
  };
}

function outcomes(root: DraftStep, walked: readonly Walked[]): Map<string, Outcome> {
  const byPath = new Map(walked.map((w) => [w.path, w]));
  const out = new Map<string, Outcome>();
  for (const { step, path } of walk(root)) {
    const w = byPath.get(path);
    if (w) out.set(step.id, outcome(w));
  }
  return out;
}

// The gateway refuses a name that differs from another alias's only in case, `_` or `-`.
const spelling = (name: string) =>
  name
    .trim()
    .toLowerCase()
    .replace(/[\s_-]+/g, "-");

/** The first free name for a copy of `name`: `name-copy`, then `name-copy-2` and on, within the
 * 200 characters an alias name may have; alias names have no spaces. */
export function copyName(name: string, taken: ReadonlySet<string>): string {
  const spelled = new Set([...taken].map(spelling));
  for (let n = 1; ; n++) {
    const suffix = n === 1 ? "-copy" : `-copy-${n}`;
    const candidate = `${name.slice(0, 200 - suffix.length)}${suffix}`;
    if (!spelled.has(spelling(candidate))) return candidate;
  }
}

export function RouteEditorPage({ org, project, alias, from }: { org: string; project: string; alias?: string | undefined; from?: string | undefined }) {
  const catalogue = useQuery(catalogueQuery(org, project));
  const one = useQuery({ ...aliasQuery(org, project, alias ?? ""), enabled: !!alias, meta: { quiet: true } });
  const source = useQuery({ ...aliasQuery(org, project, from ?? ""), enabled: !!from, meta: { quiet: true } });
  const all = useQuery({ ...aliasesQuery(org, project), enabled: !!from });
  const listed = useQuery({ ...aliasListQuery(org, project), enabled: !!alias && one.isError, meta: { quiet: true } });
  const unreadable = one.data ? undefined : listed.data?.unreadable.find((a) => a.id === alias);
  const lost = !!from && source.isError;
  useEffect(() => {
    if (lost) toast.warning(t("models.route.copyGone", "That alias no longer exists; start a new one instead"));
  }, [lost]);
  const title = alias ? (one.data?.name ?? unreadable?.name ?? t("models.aliases", "Aliases")) : t("models.route.newAlias", "New alias");
  usePageTitle(title, common.models());
  if (unreadable)
    return (
      <Frame org={org} project={project} title={title}>
        <Unreadable org={org} project={project} alias={unreadable} />
      </Frame>
    );
  if (catalogue.isError || (one.isError && !listed.isLoading))
    return (
      <Frame org={org} project={project} title={title}>
        <LoadFailed
          query={catalogue.isError ? catalogue : one}
          title={alias ? t("models.route.loadFailed", "This alias couldn't load") : t("models.route.catalogueFailed", "The catalogue couldn't load")}
        />
      </Frame>
    );
  if (catalogue.isPending || (alias && !one.isSuccess) || (from && !lost && (source.isPending || all.isPending)))
    return (
      <Frame org={org} project={project} title={title}>
        <div className="flex flex-1 items-center justify-center">
          <Loader />
        </div>
      </Frame>
    );
  const saved = one.data ? { id: one.data.id, name: one.data.name, route: one.data.route } : null;
  // Without the list of aliases, the copy takes the first name and saving says if it is taken.
  const copy = source.data ? { name: copyName(source.data.name, new Set((all.data ?? []).map((a) => a.name))), route: source.data.route } : null;
  return <Editor key={saved?.id ?? "new"} org={org} project={project} catalogue={catalogue.data} initial={saved} copy={copy} view={one.data} />;
}

function Unreadable({ org, project, alias }: { org: string; project: string; alias: UnreadableAliasView }) {
  const navigate = useNavigate();
  const canManage = useProjectRights(org, project).has("models.manage");
  const [deleting, setDeleting] = useState(false);
  return (
    <>
      <Empty
        size="lg"
        tone="error"
        icon={icons.warning}
        title={t("models.route.unreadable", "This alias needs a newer Kaeso")}
        description={t("models.route.unreadableHint", "A newer Kaeso saved it; requests are refused until you update Kaeso or delete the alias.")}
        actions={
          canManage ? (
            <Button size="sm" leadingIcon={icons.delete} onClick={() => setDeleting(true)}>
              {t("models.alias.delete", "Delete alias")}
            </Button>
          ) : undefined
        }
      />
      <DialogScope open={deleting}>
        <DeleteAliasDialog
          org={org}
          project={project}
          alias={alias}
          unreadable
          open={deleting}
          onOpenChange={setDeleting}
          onDeleted={() => void navigate({ to: "/orgs/$org/projects/$project/models", params: { org, project }, search: { tab: "aliases" } })}
        />
      </DialogScope>
    </>
  );
}

function Frame({ org, project, title, children }: { org: string; project: string; title: string; children: React.ReactNode }) {
  return (
    <>
      <PageHeader start={<Start org={org} project={project} />} title={title} place={useProjectName(org, project)} />
      {children}
    </>
  );
}

function useProjectName(org: string, project: string): string {
  return useQuery(projectQuery(org, project)).data?.name ?? "\u00a0";
}

function Start({ org, project }: { org: string; project: string }) {
  const navigate = useNavigate();
  const bar = useBar();
  return (
    <span className="flex items-center gap-4">
      {!bar && <AppFrame.MenuButton />}
      <Button
        icon={icons.chevronLeft}
        size="sm"
        variant="ghost"
        aria-label={t("models.route.back", "Back to aliases")}
        data-leads-back
        // In the bar its picture stands on the gutter.
        className="max-lg:-ml-8"
        onClick={() => void navigate({ to: "/orgs/$org/projects/$project/models", params: { org, project }, search: { tab: "aliases" } })}
      />
    </span>
  );
}

const nameMissing = (name: string) => name.trim() === "";

const isTyping = (e: KeyboardEvent) => {
  const el = e.target as HTMLElement | null;
  return !!el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.isContentEditable);
};

function Editor({
  org,
  project,
  catalogue,
  initial,
  copy,
  view,
}: {
  org: string;
  project: string;
  catalogue: CatalogueModelView[];
  initial: Saved | null;
  /** A new alias that starts with another's route, unsaved, without the template picker. */
  copy: { name: string; route: RouteStep } | null;
  view: AliasView | undefined;
}) {
  const navigate = useNavigate();
  const rights = useProjectRights(org, project);
  const needs = useNeedsRight(org, project);
  const readOnly = !rights.has("models.manage");
  const canSeeAudit = rights.has("project.audit_log.view");
  const start = initial ?? copy;
  const history = useHistory<Doc>(() => ({ name: start?.name ?? "", root: start ? fromRoute(start.route) : emptyModel() }));
  const doc = history.present;
  const [saved, setSaved] = useState<Saved | null>(initial);
  const route = useMemo(() => toRoute(doc.root), [doc.root]);
  const dirty = !saved || saved.name !== doc.name.trim() || !sameRoute(saved.route, route);
  const [selected, setSelected] = useState<string | null>(null);
  const [tab, setTab] = useState<Tab>("editor");
  const [request, setRequest] = useState<TestRequest>(() => firstRequest(doc.root));
  const [mode, setMode] = useState<TestMode>("send");
  const [prompt, setPrompt] = useState(() => t("models.route.defaultPrompt", "Say hello in one sentence."));
  const me = useSession().user.id;
  const logs = useRequestLogs();
  // Below 1280px the header can't hold the name, the tabs and every action in one row.
  const narrow = useBelowDesktop();
  const bar = useBar();
  const place = useProjectName(org, project);
  const sender = useRouteSend(org, project);
  const [started, setStarted] = useState<{ kind: Template; root: DraftStep } | null>(() => (start ? null : { kind: "single", root: history.present.root }));
  const [json, setJson] = useState(false);
  const [changes, setChanges] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [nameError, setNameError] = useState<string>();
  const [stepErrors, setStepErrors] = useState<FieldErrors>(new Map());
  const leaving = useRef(false);

  const models = useMemo(() => new Map(catalogue.map((m) => [m.id, m])), [catalogue]);
  const known = useCallback((id: string) => models.has(id), [models]);
  const labels = useCallback((id: string) => models.get(id)?.labels_requests === true, [models]);
  const problems = useMemo(() => findProblems(doc.root, known, labels), [doc.root, known, labels]);
  const shadows = useMemo(() => catalogue.some((m) => m.model_id === doc.name.trim()), [catalogue, doc.name]);
  const providerIds = useMemo(() => [...new Set(catalogue.map((m) => m.provider))], [catalogue]);
  const pickerProviders = useModelPickerProviders(org, providerIds);
  const providers = useProviders(org);
  const prices = useOrgPrices(org);
  const options = useMemo(() => catalogue.map((m) => catalogueModelOption(m, prices)), [catalogue, prices]);
  const deciders = useMemo(() => options.filter((o) => labels(o.value)), [options, labels]);

  const usesWho = useMemo(() => {
    const fields = new Set<string>();
    for (const { step } of walk(doc.root)) if (step.type === "condition") for (const r of step.rules) fields.add(r.field);
    return fields;
  }, [doc.root]);
  const keys = useQuery({ ...allKeysQuery(org, project), enabled: usesWho.has("key") || tab === "test" });
  const members = useQuery({ ...projectMembersQuery(org, project), enabled: usesWho.has("member") });
  const accounts = useQuery({ ...serviceAccountsQuery(org, project), enabled: usesWho.has("service_account") });
  const names: Names = useMemo(
    () => ({
      key: (id) => keys.data?.find((k) => k.id === id)?.name ?? id,
      member: (id) => members.data?.find((m) => m.user.id === id)?.user.name ?? id,
      serviceAccount: (id) => accounts.data?.find((a) => a.id === id)?.name ?? id,
    }),
    [keys.data, members.data, accounts.data],
  );

  const testing = tab === "test";
  const testable = problems.size === 0;
  const sending = testing && mode === "send";
  const readsTokens = useMemo(
    () => [...walk(doc.root)].some(({ step }) => step.type === "condition" && step.rules.some((r) => r.field === "input_tokens")),
    [doc.root],
  );
  const typed = useDeferredValue(readsTokens ? prompt : "");
  const test = useTrace({
    org,
    project,
    alias: saved?.id,
    route,
    root: doc.root,
    request: sending ? asSent(request, typed, me) : request,
    keys: keys.data,
    enabled: testing && testable,
  });
  const numbers = useBestNumbers({ org, project, alias: saved?.id, route, root: doc.root, request, enabled: testable });
  const trace = testing && testable ? test.trace : undefined;
  const result = sending && sender.sent?.walked && sameRoute(sender.sent.route, route) ? sender.sent.walked : null;
  const sendBlock = !rights.has("playground.use")
    ? needs("playground.use")
    : nameMissing(doc.name)
      ? t("models.route.needsName", "Give the alias a name first.")
      : undefined;
  const sendRequest = (text: string) => {
    void sender.send(text, {
      model: doc.name.trim(),
      input: text,
      stream: true,
      route,
      ...(saved ? { alias: saved.id } : {}),
      headers: sentHeaders(request),
    });
  };

  const tree = useMemo(
    () =>
      canvasTree({
        alias: doc.name,
        root: doc.root,
        models,
        providerName: providers.name,
        problems,
        names,
        ...(result ? { outcomes: outcomes(doc.root, result) } : { tries: trace?.tries }),
      }),
    [doc.name, doc.root, models, providers.name, problems, names, trace, result],
  );

  const clearErrors = () => {
    setNameError(undefined);
    setStepErrors(new Map());
  };
  const change: InspectorContext["onChange"] = (id, fn, coalesce) => {
    clearErrors();
    history.commit((d) => ({ ...d, root: map(d.root, id, fn) }), coalesce);
  };
  const addStep = (edgeId: string, kind: StepKind, insert: boolean) => {
    const edge = parseEdge(edgeId);
    clearErrors();
    const next = add(doc.root, edge, kind, insert);
    history.commit((d) => ({ ...d, root: next.root }));
    setSelected(next.added);
  };
  const removeStep = (id: string, how: Removal) => {
    clearErrors();
    const next = remove(doc.root, id, how);
    history.commit((d) => ({ ...d, root: next }));
    setSelected((s) => (s && find(next, s) ? s : null));
  };
  const addFallback = (id: string) => addStep(`fallback:${id}`, "model", false);
  const reshape = (next: DraftStep) => {
    clearErrors();
    history.commit((d) => ({ ...d, root: next }));
  };
  const openStep = (id: string | null) => {
    setTab("editor");
    setSelected(id === START ? null : id);
  };

  const save = useApiMutation({
    mutationFn: async () => {
      const name = doc.name.trim();
      if (saved)
        return data(
          await api.PATCH("/platform/v1/orgs/{org}/projects/{project}/aliases/{alias}", {
            params: { path: { org, project, alias: saved.id } },
            body: { ...(name !== saved.name ? { name } : {}), ...(!sameRoute(saved.route, route) ? { route } : {}) },
          }),
        );
      return data(await api.POST("/platform/v1/orgs/{org}/projects/{project}/aliases", { params: { path: { org, project } }, body: { name, route } }));
    },
    invalidates: projectCatalogue(org, project),
    onSuccess: (a) => {
      const created = !saved;
      setSaved({ id: a.id, name: a.name, route: a.route });
      toast(created ? t("models.alias.created", "Alias {name} created", { name: a.name }) : t("models.alias.saved", "Alias {name} saved", { name: a.name }));
      if (created) {
        leaving.current = true;
        void navigate({ to: "/orgs/$org/projects/$project/models/aliases/$alias", params: { org, project, alias: a.id }, replace: true });
      }
    },
    onError: (e) => {
      if (e.param === "name") setNameError(e.message);
      if (e.param?.startsWith("route")) {
        const at = stepAt(doc.root, e.param);
        setStepErrors(new Map([[at.step.id, { field: at.field, message: e.message }]]));
        setSelected(at.step.id);
        setTab("editor");
      }
    },
  });

  const blockingProblems = problems.size;
  const saveReason = readOnly
    ? needs("models.manage")
    : nameMissing(doc.name)
      ? t("models.route.needsName", "Give the alias a name first.")
      : blockingProblems > 0
        ? t("models.route.needsFixes", "Fix the steps marked on the route first.")
        : !dirty
          ? t("models.route.nothingToSave", "Nothing has changed since the last save.")
          : undefined;
  const canSave = !saveReason;

  const question = useLeaveQuestion(
    () => dirty && !leaving.current && !readOnly,
    () => dirty && !readOnly,
  );

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey;
      if (!mod) return;
      const key = e.key.toLowerCase();
      if (key === "s") {
        e.preventDefault();
        if (canSave && !save.isPending) save.mutate();
        return;
      }
      if (isTyping(e) || readOnly || tab !== "editor") return;
      if (key === "z" && !e.shiftKey) {
        e.preventDefault();
        history.undo();
      } else if ((key === "z" && e.shiftKey) || key === "y") {
        e.preventDefault();
        history.redo();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [canSave, save, readOnly, tab, history]);

  const selectedStep = selected && selected !== START ? find(doc.root, selected) : undefined;
  const ctx: InspectorContext = {
    org,
    project,
    root: doc.root,
    readOnly,
    options,
    deciders,
    providers: pickerProviders,
    problems,
    numbers,
    numbersShown: testable,
    numbersFor: { tokens: request.tokens, streamed: request.features.includes("streaming") },
    errors: stepErrors,
    stepName: (s) => stepName(s, { models, names }),
    onChange: change,
    onRemove: removeStep,
    onMove: (id: string, to: Move) => reshape(move(doc.root, id, to)),
    onAddFallback: addFallback,
  };

  const kindLabel = (kind: StepKind, insert: boolean) =>
    kind === "classify"
      ? t("models.route.insertClassify", "Classify the request")
      : insert
        ? kind === "model"
          ? t("models.route.insertModel", "Try a model first")
          : kind === "condition"
            ? t("models.route.insertCondition", "Branch on a condition")
            : kind === "split"
              ? t("models.route.insertSplit", "Split the traffic")
              : t("models.route.insertBest", "Choose the best model")
        : kind === "model"
          ? t("models.route.addModel", "Fall back to a model")
          : kind === "condition"
            ? t("models.route.addCondition", "Fall back by a condition")
            : kind === "split"
              ? t("models.route.addSplit", "Fall back to a split")
              : t("models.route.addBest", "Fall back to the best model");

  const kindsAt = (edge: string) => KINDS.filter((kind) => kind !== "classify" || classifyFits(doc.root, parseEdge(edge)));

  const addMenu = (slot: { edge: string; insert: boolean }) => (
    <>
      {kindsAt(slot.edge).map((kind) => (
        <Menu.Item key={kind} icon={KIND_ICON[kind]} onClick={() => addStep(slot.edge, kind, slot.insert)}>
          {kindLabel(kind, slot.insert)}
        </Menu.Item>
      ))}
    </>
  );

  const nodeActions = (id: string) => {
    if (id === START) return null;
    const step = find(doc.root, id);
    const parent = parentEdge(doc.root, id);
    const ways = removals(doc.root, id);
    const shifts = moves(doc.root, id);
    return (
      <>
        {parent &&
          kindsAt(edgeId(parent)).map((kind) => (
            <Menu.Item key={kind} icon={KIND_ICON[kind]} onClick={() => addStep(edgeId(parent), kind, true)}>
              {kindLabel(kind, true)}
            </Menu.Item>
          ))}
        {(shifts.length > 0 || step?.type === "condition") && <Menu.Separator />}
        {shifts.map((to) => (
          <Menu.Item key={to} icon={to === "earlier" ? icons.moveUp : icons.moveDown} onClick={() => reshape(move(doc.root, id, to))}>
            {moveLabel[to]()}
          </Menu.Item>
        ))}
        {step?.type === "condition" && (
          <Menu.Item icon={icons.swap} onClick={() => reshape(swapBranches(doc.root, id))}>
            {t("models.route.swapBranches", "Swap Then and Else")}
          </Menu.Item>
        )}
        {ways.length > 0 && (
          <>
            <Menu.Separator />
            <Menu.Item icon={icons.delete} variant="danger" onClick={() => ways[0] && removeStep(id, ways[0])}>
              {t("models.route.removeStep", "Remove step")}
            </Menu.Item>
          </>
        )}
      </>
    );
  };

  const restore = (v: Version) => {
    clearErrors();
    history.commit(() => ({ name: v.name, root: fromRoute(v.route) }));
    setTab("editor");
    setSelected(null);
    toast(t("models.route.restored", "Version restored; save to make it live"));
  };

  const panel = testing ? (
    <TestPanel
      mode={mode}
      onMode={setMode}
      request={request}
      onRequest={setRequest}
      prompt={prompt}
      onPrompt={setPrompt}
      root={doc.root}
      blocked={!testable}
      sendBlock={sendBlock}
      trace={trace}
      error={test.error}
      loading={test.loading}
      sent={sender.sent}
      busy={sender.busy}
      onSend={sendRequest}
      onStop={sender.stop}
      onOpenLog={
        logs && rights.has("logs.metadata.view")
          ? (log: string) => void navigate({ to: "/orgs/$org/projects/$project/logs", params: { org, project }, search: { log } })
          : undefined
      }
      keys={keys.data}
      models={models}
      names={names}
      providerName={providers.name}
      stepName={(s) => stepName(s, { models, names })}
    />
  ) : selectedStep?.type === "model" ? (
    <ModelPanel key={selectedStep.id} ctx={ctx} step={selectedStep} />
  ) : selectedStep?.type === "condition" ? (
    <ConditionPanel key={selectedStep.id} ctx={ctx} step={selectedStep} />
  ) : selectedStep?.type === "split" ? (
    <SplitPanel key={selectedStep.id} ctx={ctx} step={selectedStep} />
  ) : selectedStep?.type === "best" ? (
    <BestPanel key={selectedStep.id} ctx={ctx} step={selectedStep} />
  ) : selectedStep?.type === "classify" ? (
    <ClassifyPanel key={selectedStep.id} ctx={ctx} step={selectedStep} />
  ) : (
    <AliasPanel
      name={doc.name}
      onName={(name) => {
        setNameError(undefined);
        history.commit((d) => ({ ...d, name }), "name");
      }}
      nameError={nameError}
      readOnly={readOnly}
      shadows={shadows}
      problems={blockingProblems}
      {...(!saved && !copy && !readOnly
        ? {
            templates: {
              value: started && started.root === doc.root ? started.kind : null,
              onPick: (kind: Template) => {
                const next = template(
                  kind,
                  catalogue.filter((m) => !m.effective.decisions?.only).map((m) => m.id),
                  deciders.map((o) => o.value),
                  {
                    simple: templateLabels.simple(),
                    complex: templateLabels.complex(),
                    code: templateLabels.code(),
                    writing: templateLabels.writing(),
                  },
                );
                reshape(next);
                setStarted({ kind, root: next });
                setRequest(firstRequest(next));
              },
            },
          }
        : {})}
    />
  );

  const seeRequests =
    saved && logs && rights.has("logs.metadata.view")
      ? () => void navigate({ to: "/orgs/$org/projects/$project/logs", params: { org, project }, search: { alias: saved.name } })
      : undefined;
  const duplicate =
    saved && !readOnly
      ? () =>
          void navigate({
            to: "/orgs/$org/projects/$project/models/aliases/$alias",
            params: { org, project, alias: "new" },
            search: { from: saved.id },
          })
      : undefined;

  return (
    <>
      <PageHeader
        start={<Start org={org} project={project} />}
        className="wide-tabs"
        place={place}
        title={saved?.name ?? (doc.name.trim() || t("models.route.newAlias", "New alias"))}
        tabs={
          <Tabs variant="pill" value={tab} onValueChange={(v) => setTab(v === "audit" || v === "test" ? v : "editor")}>
            <Tabs.List aria-label={t("models.route.views", "Alias views")}>
              <Tabs.Tab value="editor">{t("models.route.editor", "Editor")}</Tabs.Tab>
              <Tabs.Tab value="test">{t("models.route.testTab", "Test")}</Tabs.Tab>
              {saved && canSeeAudit && <Tabs.Tab value="audit">{t("models.route.auditLog", "Audit log")}</Tabs.Tab>}
            </Tabs.List>
          </Tabs>
        }
        actions={
          <span className="flex flex-wrap items-center justify-end gap-8">
            {!readOnly && !bar && (
              <>
                <Button
                  size="sm"
                  icon={icons.undo}
                  variant="ghost"
                  aria-label={t("models.route.undo", "Undo")}
                  disabled={!history.canUndo || tab !== "editor"}
                  onClick={history.undo}
                />
                <Button
                  size="sm"
                  icon={icons.redo}
                  variant="ghost"
                  aria-label={t("models.route.redo", "Redo")}
                  disabled={!history.canRedo || tab !== "editor"}
                  onClick={history.redo}
                />
              </>
            )}
            {narrow ? (
              <Menu>
                <Menu.Trigger>
                  <Button
                    size="sm"
                    icon={icons.more}
                    variant="ghost"
                    aria-label={t("models.alias.actionsFor", "Actions for {name}", {
                      name: saved?.name ?? (doc.name.trim() || t("models.route.newAlias", "New alias")),
                    })}
                  />
                </Menu.Trigger>
                <Menu.Content align="end">
                  {bar && !readOnly && tab === "editor" && (
                    <>
                      <Menu.Item icon={icons.undo} disabled={!history.canUndo} onClick={history.undo}>
                        {t("models.route.undo", "Undo")}
                      </Menu.Item>
                      <Menu.Item icon={icons.redo} disabled={!history.canRedo} onClick={history.redo}>
                        {t("models.route.redo", "Redo")}
                      </Menu.Item>
                    </>
                  )}
                  {seeRequests && (
                    <Menu.Item icon={icons.requestLog} onClick={seeRequests}>
                      {t("models.route.seeRequests", "See its requests")}
                    </Menu.Item>
                  )}
                  {saved && !readOnly && (
                    <Menu.Item
                      icon={icons.audit}
                      disabled={!dirty}
                      {...(dirty ? {} : { description: t("models.route.nothingToSave", "Nothing has changed since the last save.") })}
                      onClick={() => setChanges(true)}
                    >
                      {t("models.route.changes", "Changes")}
                    </Menu.Item>
                  )}
                  <Menu.Item icon={icons.code} onClick={() => setJson(true)}>
                    {t("models.route.showJson", "Show as JSON")}
                  </Menu.Item>
                  {duplicate && (
                    <Menu.Item icon={icons.copy} onClick={duplicate}>
                      {t("models.alias.duplicate", "Duplicate")}
                    </Menu.Item>
                  )}
                  {saved && !readOnly && (
                    <Menu.Item icon={icons.delete} variant="danger" onClick={() => setDeleting(true)}>
                      {t("models.alias.delete", "Delete alias")}
                    </Menu.Item>
                  )}
                </Menu.Content>
              </Menu>
            ) : (
              <>
                {seeRequests && (
                  <Button size="sm" variant="ghost" leadingIcon={icons.requestLog} onClick={seeRequests}>
                    {t("models.route.seeRequests", "See its requests")}
                  </Button>
                )}
                {saved && !readOnly && (
                  <Button
                    size="sm"
                    variant="ghost"
                    disabled={!dirty}
                    {...(dirty ? {} : { disabledReason: t("models.route.nothingToSave", "Nothing has changed since the last save.") })}
                    onClick={() => setChanges(true)}
                  >
                    {t("models.route.changes", "Changes")}
                  </Button>
                )}
                <Button size="sm" icon={icons.code} variant="ghost" aria-label={t("models.route.showJson", "Show as JSON")} onClick={() => setJson(true)} />
                {duplicate && <Button size="sm" icon={icons.copy} variant="ghost" aria-label={t("models.alias.duplicate", "Duplicate")} onClick={duplicate} />}
                {saved && !readOnly && (
                  <Button
                    size="sm"
                    icon={icons.delete}
                    variant="ghost"
                    aria-label={t("models.alias.delete", "Delete alias")}
                    onClick={() => setDeleting(true)}
                  />
                )}
              </>
            )}
            {!readOnly && (
              <Button
                size="sm"
                variant="primary"
                loading={save.isPending}
                disabled={!canSave}
                {...(saveReason ? { disabledReason: saveReason } : {})}
                onClick={() => canSave && save.mutate()}
              >
                {saved ? t("models.route.save", "Save") : t("models.createAlias", "Create alias")}
              </Button>
            )}
          </span>
        }
      />
      {tab === "audit" && saved ? (
        <AliasAuditLog org={org} project={project} alias={saved.id} current={{ name: doc.name, route }} readOnly={readOnly} onRestore={restore} />
      ) : (
        <FlowWorkspace panel={panel} panelLabel={t("models.route.inspector", "Step settings")}>
          <FlowCanvas
            aria-label={t("models.route.canvasLabel", "Route of {name}", { name: doc.name.trim() || t("models.route.newAlias", "New alias") })}
            root={tree}
            selected={testing ? null : (selected ?? null)}
            trace={result ? [START, ...pathIds(doc.root, result)] : trace ? [START, ...trace.ids] : undefined}
            busy={sending && sender.busy && !result}
            onSelect={(id) => {
              if (testing) {
                if (id) openStep(id);
                return;
              }
              setSelected(id);
            }}
            {...(!readOnly && !testing
              ? {
                  addMenu,
                  nodeActions,
                  onDelete: (id: string) => {
                    const how = defaultRemoval(doc.root, id);
                    if (how) removeStep(id, how);
                  },
                }
              : {})}
          />
        </FlowWorkspace>
      )}
      <RouteJsonDialog open={json} onOpenChange={setJson} name={doc.name.trim()} route={route} />
      {saved && (
        <RouteChangesDialog
          open={changes}
          onOpenChange={setChanges}
          saved={{ name: saved.name, route: saved.route }}
          draft={{ name: doc.name.trim(), route }}
        />
      )}
      {saved && view && (
        <DialogScope open={deleting}>
          <DeleteAliasDialog
            org={org}
            project={project}
            alias={{ ...view, id: saved.id, name: saved.name }}
            open={deleting}
            onOpenChange={setDeleting}
            onDeleted={() => {
              leaving.current = true;
              void navigate({ to: "/orgs/$org/projects/$project/models", params: { org, project }, search: { tab: "aliases" } });
            }}
          />
        </DialogScope>
      )}
      <AlertDialog
        open={question.asked}
        onOpenChange={(o) => !o && question.stay()}
        tone="danger"
        title={t("models.route.leaveTitle", "Leave without saving?")}
        description={t("models.route.leaveHint", "Your changes to this route are lost; requests keep taking the saved route.")}
        confirmLabel={t("models.route.leave", "Leave")}
        onConfirm={question.leave}
      />
    </>
  );
}
