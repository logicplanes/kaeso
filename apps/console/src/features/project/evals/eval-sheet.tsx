import { useRef, useState } from "react";
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import {
  AlertDialog,
  Badge,
  Banner,
  Button,
  CodeBlock,
  Dialog,
  DialogScope,
  Empty,
  KeyValue,
  Link,
  List,
  Progress,
  Section,
  Sheet,
  Skeleton,
  Status,
  Table,
  Text,
  icons,
} from "@logicplanes/kaeso-ui";
import { formatDate, formatNumber, formatRelative } from "@logicplanes/kaeso-ui/format";
import { timeTaken } from "~/format/time-taken";
import { api, data } from "~/api/client";
import { saveExport } from "~/api/download";
import { isApiError } from "~/api/errors";
import type { CandidateView, EvalItemView, EvalView, ResultView } from "~/api/generated/types";
import { datasetsQuery } from "~/api/queries/datasets";
import { evalPath, evalQuery, evalResultsQuery, evalsKey } from "~/api/queries/evals";
import { toastApiError } from "~/api/toast-error";
import { useApiMutation } from "~/auth/mutation";
import { useProjectRights } from "~/auth/rights";
import { LoadFailed } from "~/features/org/load-failed";
import { shownCost } from "~/format/currency";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { toast } from "~/shell/toast";
import { expectedText, itemTitle } from "../datasets/text";
import { usePartyName } from "../keys/party";
import { useGatewayErrors } from "../logs/messages";
import { versionName } from "../prompts/text";
import { estimateText, isOpen, passRate, progress, progressLabel, scorerName, shownState, stateLabel, stateTone } from "./text";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";

type Score = { scorer: number; name: string; score: number | null; passed: boolean | null; reason?: string };

const scoresOf = (r: ResultView): Score[] => r.scores as unknown as Score[];

export const candidateName = (c: CandidateView): string =>
  c.prompt
    ? t("project.evals.withPrompt", "{model} with {prompt} {version}", { model: c.model, prompt: c.prompt.name, version: versionName(c.prompt.version) })
    : c.model;

export function EvalSheet({ org, project, evalId, onClose }: { org: string; project: string; evalId: string | undefined; onClose: () => void }) {
  const run = useQuery({ ...evalQuery(org, project, evalId ?? ""), enabled: !!evalId });
  return (
    <Sheet open={!!evalId} onOpenChange={(o) => !o && onClose()} modal={false} size="lg" title={run.data?.name ?? t("project.evals.one", "Eval")}>
      {evalId && <EvalBody key={evalId} org={org} project={project} evalId={evalId} onClose={onClose} />}
    </Sheet>
  );
}

function EvalBody({ org, project, evalId, onClose }: { org: string; project: string; evalId: string; onClose: () => void }) {
  const rights = useProjectRights(org, project);
  const run = useQuery(evalQuery(org, project, evalId));
  const datasets = useQuery(datasetsQuery(org, project));
  const partyName = usePartyName(org, project);
  const [cancelling, setCancelling] = useState(false);
  const [opened, setOpened] = useState<EvalItemView | undefined>(undefined);
  const cancel = useApiMutation({
    mutationFn: async () =>
      data(await api.POST("/platform/v1/orgs/{org}/projects/{project}/evals/{eval}/cancel", { params: { path: { org, project, eval: evalId } } })),
    invalidates: [evalsKey(org, project)],
    onSuccess: () => {
      toast(t("project.evals.cancelled", "Eval cancelled"));
      setCancelling(false);
    },
  });

  if (run.isPending) return <Skeleton announce shape="fields" />;
  if (run.isError) {
    return isApiError(run.error) && run.error.type === "not_found" ? (
      <Empty
        size="md"
        icon={icons.evals}
        title={t("project.evals.notFound", "This eval doesn't exist or was removed.")}
        actions={
          <Button size="sm" onClick={onClose}>
            {t("project.evals.back", "Back to evals")}
          </Button>
        }
      />
    ) : (
      <LoadFailed size="md" query={run} title={t("project.evals.loadFailed", "Couldn't load this eval.")} />
    );
  }
  const e = run.data;
  const { ended, total } = progress(e);
  const state = shownState(e);
  const dataset = datasets.data?.find((d) => d.id === e.dataset_id);
  const canRun = rights.has("evals.run");
  const by = e.started_by_user ? partyName({ kind: "user", id: e.started_by_user }) : partyName({ kind: "service_account", id: e.started_by_service_account });
  const estimate = e.estimate && shownCost({ cost: e.estimate, currency: "USD" });

  return (
    <div className="flex flex-col gap-32">
      {(e.state === "budget_exhausted" || e.state === "failed") && e.state_reason && (
        <Banner tone={stateTone(e.state) === "danger" ? "danger" : "warning"}>{e.state_reason}</Banner>
      )}
      <KeyValue
        items={[
          { label: t("project.evals.stateLabel", "State"), value: <Status tone={stateTone(state)}>{stateLabel(state)}</Status> },
          {
            label: t("project.evals.dataset", "Dataset"),
            value: <Link href={`/orgs/${org}/projects/${project}/evals?tab=datasets&dataset=${e.dataset_id}`}>{dataset?.name ?? e.dataset_id}</Link>,
          },
          {
            label: t("project.evals.startedBy", "Started by"),
            value: t("project.evals.startedByValue", "{who}, {when}", { who: by, when: formatRelative(e.created_at) }),
          },
          ...(estimate ? [{ label: t("project.evals.estimateLabel", "Estimate"), value: estimateText(estimate, e.estimate_complete) }] : []),
          ...(e.finished_at ? [{ label: t("project.evals.ended", "Ended"), value: formatDate(e.finished_at, { time: true }) }] : []),
        ]}
      />
      <Progress value={total ? ended / total : 0} label={t("project.evals.progress", "Calls")} valueLabel={progressLabel(e)} />
      <div className="flex flex-wrap gap-8">
        {isOpen(e) &&
          !e.cancel_requested_at &&
          (canRun ? (
            <Button size="sm" leadingIcon={icons.stop} loading={cancel.isPending} onClick={() => setCancelling(true)}>
              {t("project.evals.cancel", "Cancel eval")}
            </Button>
          ) : null)}
        <Export org={org} project={project} run={e} />
      </div>
      <Summary run={e} />
      <Results org={org} project={project} run={e} onOpen={setOpened} />
      <AlertDialog
        open={cancelling}
        onOpenChange={setCancelling}
        tone="warning"
        title={t("project.evals.cancelTitle", "Cancel eval?")}
        description={tRich("project.evals.cancelHint", "{name} makes no more calls; the results so far stay.", { name: <Named>{e.name}</Named> })}
        confirmLabel={t("project.evals.cancel", "Cancel eval")}
        loading={cancel.isPending}
        onConfirm={() => cancel.mutate()}
      />
      <DialogScope open={!!opened}>
        {opened && <ResultDialog org={org} project={project} run={e} item={opened} onClose={() => setOpened(undefined)} />}
      </DialogScope>
    </div>
  );
}

function Summary({ run }: { run: EvalView }) {
  const scorers = run.scorers as unknown as { type: string }[];
  return (
    <Section title={t("project.evals.summary", "How the candidates did")} spacing="none">
      <Table aria-label={t("project.evals.summary", "How the candidates did")}>
        <Table.Head>
          <Table.Row>
            <Table.HeaderCell>{t("project.evals.candidates", "Candidates")}</Table.HeaderCell>
            {scorers.map((s, i) => (
              <Table.HeaderCell key={i}>{scorerName(s.type)}</Table.HeaderCell>
            ))}
            <Table.HeaderCell align="end">{t("project.evals.failedCalls", "Failed")}</Table.HeaderCell>
            <Table.HeaderCell align="end">{common.cost()}</Table.HeaderCell>
            <Table.HeaderCell align="end">{t("project.evals.latency", "Mean time")}</Table.HeaderCell>
          </Table.Row>
        </Table.Head>
        <Table.Body>
          {run.candidates.map((c) => {
            const shown = shownCost({ cost: c.cost, converted_cost: c.converted_cost, currency: run.currency });
            return (
              <Table.Row key={c.id}>
                <Table.Cell className="whitespace-nowrap">{candidateName(c)}</Table.Cell>
                {scorers.map((_, i) => {
                  const s = c.scorers.find((x) => x.scorer === i);
                  return (
                    <Table.Cell key={i} className="whitespace-nowrap">
                      {s && s.scored
                        ? t("project.evals.scoreCell", "{rate} passed, mean {mean}", {
                            rate: passRate(s.passed, s.scored),
                            mean: formatNumber(s.mean ?? 0, { maximumFractionDigits: 2 }),
                          })
                        : passRate(0, 0)}
                    </Table.Cell>
                  );
                })}
                <Table.Cell align="end">{formatNumber(c.failed)}</Table.Cell>
                <Table.Cell align="end" className="whitespace-nowrap">
                  {shown.money.cost(shown.amount)}
                </Table.Cell>
                <Table.Cell align="end" className="whitespace-nowrap">
                  {c.mean_latency_ms != null ? timeTaken(c.mean_latency_ms) : passRate(0, 0)}
                </Table.Cell>
              </Table.Row>
            );
          })}
        </Table.Body>
      </Table>
    </Section>
  );
}

function Results({ org, project, run, onOpen }: { org: string; project: string; run: EvalView; onOpen: (item: EvalItemView) => void }) {
  const results = useInfiniteQuery(evalResultsQuery(org, project, run.id, run.state));
  const rows = results.data?.pages.flatMap((p) => p.data) ?? [];
  return (
    <Section title={t("project.evals.items", "Items")} spacing="none">
      {results.isPending ? (
        <Skeleton announce shape="fields" />
      ) : results.isError ? (
        <LoadFailed size="compact" query={results} title={t("project.evals.resultsFailed", "The results couldn't load")} />
      ) : (
        <List
          aria-label={t("project.evals.items", "Items")}
          density="compact"
          items={rows.map((item) => ({
            id: item.item_id,
            title: item.input ? itemTitle(item.input) : t("project.evals.itemRemoved", "An item removed from the dataset"),
            meta: (
              <span className="flex flex-wrap items-center justify-end gap-4">
                {item.results.map((r, i) => (
                  <ResultBadge key={r.candidate_id} n={i + 1} result={r} />
                ))}
              </span>
            ),
          }))}
          onOpen={(row) => {
            const found = rows.find((i) => i.item_id === row.id);
            if (found) onOpen(found);
          }}
          hasMore={results.hasNextPage}
          loadingMore={results.isFetchingNextPage}
          onLoadMore={() => void results.fetchNextPage()}
        />
      )}
    </Section>
  );
}

function ResultBadge({ n, result }: { n: number; result: ResultView }) {
  const scores = scoresOf(result).filter((s) => s.passed !== null);
  const passed = scores.filter((s) => s.passed).length;
  if (result.state === "failed") return <Badge tone="danger">{t("project.evals.badgeFailed", "{n}: failed", { n })}</Badge>;
  if (result.state === "running") return <Badge tone="info">{t("project.evals.badgeRunning", "{n}: running", { n })}</Badge>;
  if (result.state === "skipped") return <Badge>{t("project.evals.badgeSkipped", "{n}: skipped", { n })}</Badge>;
  if (result.state !== "done") return <Badge>{t("project.evals.badgeWaiting", "{n}: waiting", { n })}</Badge>;
  if (!scores.length) return <Badge>{t("project.evals.badgeDone", "{n}: done", { n })}</Badge>;
  return (
    <Badge tone={passed === scores.length ? "success" : passed === 0 ? "danger" : "warning"}>
      {t("project.evals.badgePassed", "{n}: {passed} of {count}", { n, passed, count: scores.length })}
    </Badge>
  );
}

// A gateway message in the console's language, as the gateway wrote it until the translations are in.
function useMessages(wanted: boolean): (message: string) => string {
  const errors = useGatewayErrors(wanted);
  return (message) => errors?.translateMessage(message) ?? message;
}

function ResultText({ result: r }: { result: ResultView }) {
  const inWords = useMessages(Boolean(r.error));
  if (r.state === "failed" && r.error) return <Text tone="danger">{inWords(r.error)}</Text>;
  if (r.text !== null && r.text !== undefined) return <CodeBlock lang="text" code={r.text || t("project.evals.emptyReply", "An empty reply")} wrap />;
  if (r.state === "running") return <Text tone="secondary">{t("project.evals.sending", "Its call is running now.")}</Text>;
  if (r.state === "skipped") {
    return <Text tone="secondary">{r.error ? inWords(r.error) : t("project.evals.skippedHint", "Not sent; the eval ended first.")}</Text>;
  }
  if (r.error)
    return <Text tone="secondary">{t("project.evals.retrying", "Its last call failed and is tried again: {error}", { error: inWords(r.error) })}</Text>;
  return <Text tone="secondary">{t("project.evals.notYet", "Not sent yet.")}</Text>;
}

function ResultDialog({ org, project, run, item, onClose }: { org: string; project: string; run: EvalView; item: EvalItemView; onClose: () => void }) {
  const expected = expectedText(item.expected);
  const inWords = useMessages(item.results.some((r) => scoresOf(r).some((s) => s.reason)));
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      size="lg"
      title={item.input ? itemTitle(item.input) : t("project.evals.itemRemoved", "An item removed from the dataset")}
    >
      <div className="flex flex-col gap-24">
        {item.input ? (
          <CodeBlock title={t("project.evals.request", "Request")} lang="json" code={JSON.stringify(item.input, null, 2)} collapseAfter={8} />
        ) : null}
        {expected && <CodeBlock title={t("project.evals.expected", "Expected reply")} lang="text" code={expected} wrap />}
        {item.results.map((r) => {
          const c = run.candidates.find((x) => x.id === r.candidate_id);
          return (
            <Section key={r.candidate_id} title={c ? candidateName(c) : r.candidate_id} spacing="none">
              <div className="flex flex-col gap-12">
                <ResultText result={r} />
                <KeyValue
                  items={[
                    ...scoresOf(r).map((s) => ({
                      label: scorerName(s.name),
                      value:
                        s.score === null
                          ? s.reason
                            ? inWords(s.reason)
                            : t("project.evals.notScored", "Not scored")
                          : s.reason
                            ? t("project.evals.scoreWhy", "{score}, {verdict}: {reason}", {
                                score: formatNumber(s.score, { maximumFractionDigits: 2 }),
                                verdict: s.passed ? t("project.evals.passed", "passed") : t("project.evals.notPassed", "not passed"),
                                reason: inWords(s.reason),
                              })
                            : t("project.evals.scoreValue", "{score}, {verdict}", {
                                score: formatNumber(s.score, { maximumFractionDigits: 2 }),
                                verdict: s.passed ? t("project.evals.passed", "passed") : t("project.evals.notPassed", "not passed"),
                              }),
                    })),
                    ...r.feedback.map((f) => ({ label: f.name, value: formatNumber(f.score, { maximumFractionDigits: 2 }) })),
                    ...(r.latency_ms != null ? [{ label: t("project.evals.time", "Time"), value: timeTaken(r.latency_ms) }] : []),
                    ...(r.request_id
                      ? [
                          {
                            label: t("project.evals.requestLog", "Request"),
                            value: <Link href={`/orgs/${org}/projects/${project}/logs?log=${r.request_id}`}>{r.request_id}</Link>,
                          },
                        ]
                      : []),
                  ]}
                />
              </div>
            </Section>
          );
        })}
      </div>
    </Dialog>
  );
}

function Export({ org, project, run }: { org: string; project: string; run: EvalView }) {
  const [busy, setBusy] = useState(false);
  const abort = useRef<AbortController | null>(null);
  const go = async () => {
    abort.current = new AbortController();
    setBusy(true);
    try {
      const path = evalPath(org, project, run.id);
      const done = await saveExport(
        `${path}/export`,
        { name: `kaeso-eval-${run.id}.csv`, description: t("project.evals.csv", "CSV"), mime: "text/csv", extension: "csv" },
        { check: path, signal: abort.current.signal, onSaving: () => undefined, onProgress: () => undefined },
      );
      if (done.kind === "saved") toast(t("project.evals.exported", "Results saved as {name}", { name: done.name }));
    } catch (err) {
      toastApiError(err);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Button size="sm" leadingIcon={icons.download} loading={busy} onClick={() => void go()}>
      {common.export()}
    </Button>
  );
}
