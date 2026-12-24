import { useEffect, useMemo, useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AlertDialog,
  Badge,
  Banner,
  Button,
  CodeBlock,
  Collapsible,
  CopyButton,
  DialogScope,
  Empty,
  JsonView,
  KeyValue,
  Link,
  ProviderBadge,
  RequestTimeline,
  Section,
  Sheet,
  Skeleton,
  Stat,
  StatGroup,
  StatusCode,
  Switch,
  Tabs,
  Tag,
  Text,
  Tooltip,
  UsageBreakdown,
  icons,
} from "@logicplanes/kaeso-ui";
import { LoadFailed } from "~/features/org/load-failed";
import { formatBytes, formatDate, formatNumber, formatPercent } from "@logicplanes/kaeso-ui/format";
import { isApiError } from "~/api/errors";
import type { LogClientSessionView, LogEntryView, RouteLabelView } from "~/api/generated/types";
import { logEntryQuery, type LogFilters } from "~/api/queries/logs";
import type { SearchPatch } from "~/search";
import { projectMembersQuery, serviceAccountsQuery } from "~/api/queries/members";
import { useModelApiOrigin } from "~/auth/addresses";
import { dialectLabel, errorKindLabel } from "~/format/labels";
import { useProviders } from "~/kaeso/providers";
import { shownCost } from "~/format/currency";
import { curlCommand } from "./curl";
import { describeUserAgent } from "~/format/user-agent";
import { clientLabel } from "~/format/clients";
import { playgroundModelsQuery } from "~/api/queries/playground";
import { orgProjectsQuery } from "~/api/queries/projects";
import { aliasesQuery, catalogueQuery } from "~/api/queries/models";
import { usePartyName } from "../keys/party";
import { inputTokens, totalTokens } from "~/kaeso/tokens";
import { cachedShare, isEmbedding, isRerank, sentWithoutBreakpoint } from "./columns";
import type { LiveRow, Output } from "./running";
import { RunningStatus, RunningSummary } from "./running-cells";
import { ReportedBy } from "../sources/reported-by";
import { NotLogged } from "./not-logged";
import { mediaCount, mediaLabel } from "./media";
import { decisionAnswers, decisionView, embeddingsView, isKnownReplyForm, replyView, requestView, type DecisionView } from "./render";
import { collectMedia, forReading } from "./logged-media";
import { MediaList } from "./kept-media";
import { microseconds, seconds, startedLabel } from "./timing";
import { logMessage, useGatewayErrors } from "./messages";
import { CodeText } from "~/kaeso/code-text";
import { usePhone } from "~/shell/use-phone";
import { useRememberRecent } from "~/shell/recent";
import { useProjectRights } from "~/auth/rights";
import { FeedbackSection } from "./feedback";
import { agentLabel, requestClassLabel } from "./client-sessions";
import { FromLogsDialog } from "../datasets/from-logs-dialog";
import { useGroupNames } from "./groups";
import { useSourceNames } from "../sources/names";
import { useNeedsRight } from "~/auth/needs-right";
import { trippedText } from "./agent-tripped";
import { toast } from "~/shell/toast";
import { readDraft, writeDraft } from "../playground/draft";
import { playgroundStart } from "./playground-start";
import { foundLabel, guardrailActionLabel, guardrailFailureLabel, guardrailPhaseLabel } from "~/format/guardrails";
import { bestNumber, byLabel, unclassifiedLabel } from "../models/route-editor/labels";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { SessionStop } from "./session-stop";

type ConversationModule = typeof import("./conversation");
let conversationModule: ConversationModule | undefined;
const loadConversation = () => import("./conversation").then((m) => (conversationModule = m));

function useConversation() {
  const [mod, setMod] = useState(conversationModule);
  useEffect(() => {
    if (mod) return;
    let live = true;
    void loadConversation().then((m) => live && setMod(m));
    return () => {
      live = false;
    };
  }, [mod]);
  return mod;
}

function ConversationPending({ messages }: { messages: number }) {
  return (
    <div className="flex flex-col gap-24" aria-busy="true">
      {Array.from({ length: Math.min(messages, 4) }, (_, i) => (
        <div key={i} className="flex flex-col gap-8">
          <Skeleton shape="line" className="w-64" />
          <Skeleton lines={3} />
        </div>
      ))}
    </div>
  );
}

/** One filter of the request log, set from a value the inspector shows. */
export type InspectorFilter = SearchPatch<
  Pick<
    LogFilters,
    | "status"
    | "model"
    | "provider"
    | "alias"
    | "route_label"
    | "key"
    | "member"
    | "group"
    | "tag"
    | "source_id"
    | "prompt"
    | "prompt_version"
    | "client_session"
    | "client_prompt"
    | "client_agent"
    | "repository"
    | "branch"
  >
>;

export function LogInspector({
  org,
  project,
  logId,
  summary,
  output,
  keyName,
  onClose,
  onFilter,
}: {
  org: string;
  project: string;
  logId: string | undefined;
  /** The list's row of the request, when it was opened from the list: it has everything the header shows. */
  summary?: LiveRow | undefined;
  /** Output so far of the requests that still run. */
  output: ReadonlyMap<string, Output>;
  keyName: (id: string) => string;
  onClose: () => void;
  /** Narrows the list to the requests that share a value; the inspector stays open. */
  onFilter: (filter: InspectorFilter) => void;
}) {
  // A request that still runs has no log entry yet; its row stands in until the entry lands.
  const running = summary?.id === logId ? summary?.running : undefined;
  const entry = useQuery({ ...logEntryQuery(org, project, logId ?? ""), enabled: !!logId && !running });
  const modelName = useModelName(org, project);
  const rights = useProjectRights(org, project);
  const e = running ? undefined : entry.data;
  // The header is drawn from the list's row while the request loads, so it's final from the first frame: on a phone the
  // subtitle wraps beside the actions, and a different subtitle or set of actions would push the body down.
  const head = e ?? (summary?.id === logId ? summary : undefined);
  const playground = rights.has("logs.content.view") && rights.has("playground.use");
  const toDataset = rights.has("datasets.logs.add");
  const readsContent = rights.has("logs.content.view");
  // A running request of a session can stop its session from here; the session view does it for one that ended. A stop
  // reaches only what apps send through the model API, so a Playground request can't stop a session.
  const stoppable = running && summary?.source === "api" && rights.has("sessions.stop") ? summary.client_session?.id : undefined;
  const [copying, setCopying] = useState(false);
  return (
    <>
      <Sheet
        open={!!logId}
        onOpenChange={(o) => !o && onClose()}
        modal={false}
        size="lg"
        title={
          head ? (
            <span className="flex min-w-0 items-center gap-8">
              {running ? <RunningStatus running={running} spinner /> : <StatusCode code={head.status} className="shrink-0" />}
              <span className="truncate">{head.model ? modelName(head.provider, head.model) : head.endpoint}</span>
            </span>
          ) : (
            t("logs.inspector.title", "Request")
          )
        }
        subtitle={head?.model ? `${head.endpoint} · ${logId}` : logId}
        actions={
          stoppable || head?.stream || playground || toDataset ? (
            <span className="flex items-center gap-8">
              {head?.stream && <Badge>{t("logs.inspector.streamed", "Streamed")}</Badge>}
              {stoppable && <SessionStop org={org} project={project} session={stoppable} />}
              {toDataset && (
                <Button
                  size="sm"
                  variant="ghost"
                  icon={icons.list}
                  aria-label={t("logs.inspector.addToDataset", "Add to a dataset")}
                  disabled={!e || !hasRequestContent(e, readsContent)}
                  {...(e && !hasRequestContent(e, readsContent) ? { disabledReason: notLogged() } : {})}
                  onClick={() => setCopying(true)}
                />
              )}
              {playground && (e ? <OpenInPlayground org={org} project={project} e={e} /> : <PlaygroundButton disabled />)}
            </span>
          ) : undefined
        }
      >
        {logId &&
          (running && summary ? (
            <RunningSummary key={logId} row={summary} output={output} />
          ) : (
            <Body key={logId} org={org} project={project} logId={logId} keyName={keyName} onClose={onClose} onFilter={onFilter} />
          ))}
      </Sheet>
      <DialogScope open={copying}>
        <FromLogsDialog org={org} project={project} requestId={logId} open={copying} onClose={() => setCopying(false)} />
      </DialogScope>
    </>
  );
}

const notLogged = () => t("logs.inspector.playgroundNotLogged", "This request's content wasn't logged");

// What a dataset item and the Playground start from: the request as the app sent it. Someone who may not see content gets
// no content in the entry, so whether the log kept any decides for them.
function hasRequestContent(e: LogEntryView, readsContent: boolean): boolean {
  if (!readsContent) return e.has_content;
  return e.content?.request !== undefined && e.content?.request !== null;
}

// A phone's header has no room for the label beside the model's name, so the button keeps its icon and says its name in the tooltip.
function PlaygroundButton(props: { onClick?: () => void; disabled?: boolean; disabledReason?: string }) {
  const phone = usePhone();
  const label = t("logs.inspector.openInPlayground", "Open in Playground");
  return phone ? (
    <Button size="sm" variant="ghost" icon={icons.playground} aria-label={label} {...props} />
  ) : (
    <Button size="sm" variant="ghost" leadingIcon={icons.playground} {...props}>
      {label}
    </Button>
  );
}

// Tries the logged request again in the Playground: its model, system prompt and settings in the
// address, its last user message in the composer's draft, never in the address.
// A request that can't be tried again keeps the button, disabled with the reason, so the header doesn't change when it loads.
function OpenInPlayground({ org, project, e }: { org: string; project: string; e: LogEntryView }) {
  const navigate = useNavigate();
  const [replacing, setReplacing] = useState(false);
  const start = useMemo(() => playgroundStart(e), [e]);
  // The Playground opens only on models this person may call there; it would drop any other and open empty.
  const callable = useQuery(playgroundModelsQuery(org, project)).data;
  if (!start)
    return (
      <PlaygroundButton
        disabled
        disabledReason={
          e.content?.request === undefined || e.content?.request === null
            ? notLogged()
            : t("logs.inspector.playgroundUnsupported", "The Playground can't open this kind of request")
        }
      />
    );
  if (callable && !callable.some((m) => `${m.provider}/${m.model_id}` === start.search.models))
    return <PlaygroundButton disabled disabledReason={t("logs.inspector.playgroundModel", "You can't use this request's model in the Playground")} />;
  const open = () => {
    if (start.prompt) writeDraft(project, start.prompt);
    void navigate({ to: "/orgs/$org/projects/$project/playground", params: { org, project }, search: start.search });
    if (start.systemLeftOut) toast(t("logs.inspector.systemLeftOut", "System prompt left out; it's over 8,000 characters"));
  };
  const draft = readDraft(project);
  return (
    <>
      <PlaygroundButton onClick={() => (start.prompt && draft.trim() && draft !== start.prompt ? setReplacing(true) : open())} />
      <AlertDialog
        open={replacing}
        onOpenChange={setReplacing}
        title={t("logs.inspector.replaceDraft", "Replace your unsent prompt?")}
        description={t("logs.inspector.replaceDraftHint", "The Playground holds a prompt you haven't sent; this request's last message takes its place.")}
        tone="warning"
        confirmLabel={t("logs.inspector.replace", "Replace")}
        onConfirm={open}
      />
    </>
  );
}

function Body({
  org,
  project,
  logId,
  keyName,
  onClose,
  onFilter,
}: {
  org: string;
  project: string;
  logId: string;
  keyName: (id: string) => string;
  onClose: () => void;
  onFilter: (filter: InspectorFilter) => void;
}) {
  const rights = useProjectRights(org, project);
  const entry = useQuery(logEntryQuery(org, project, logId));
  const projectName = useQuery(orgProjectsQuery(org)).data?.find((p) => p.id === project)?.name;
  useRememberRecent(
    entry.data
      ? {
          kind: "request",
          id: logId,
          label: entry.data.model ? `${entry.data.status} ${entry.data.endpoint} · ${entry.data.model}` : `${entry.data.status} ${entry.data.endpoint}`,
          href: `/orgs/${org}/projects/${project}/logs?log=${logId}`,
          detail: projectName
            ? t("logs.recentDetail", "{project}, {time}", { project: projectName, time: formatDate(entry.data.started_at, { time: true, seconds: true }) })
            : formatDate(entry.data.started_at, { time: true, seconds: true }),
        }
      : null,
  );
  const [tab, setTab] = useState("overview");
  const loaded = useConversation();
  const conversation = loaded?.default;
  if (entry.isPending) return <Skeleton announce shape="fields" lines={6} />;
  if (entry.isError) {
    return isApiError(entry.error) && entry.error.type === "not_found" ? (
      <Empty
        size="md"
        icon={icons.requestLog}
        title={t("logs.inspector.notFound", "This request doesn't exist or was removed.")}
        actions={<Button onClick={onClose}>{t("logs.inspector.back", "Back to requests")}</Button>}
      />
    ) : (
      <LoadFailed size="md" query={entry} title={t("logs.inspector.loadFailed", "Couldn't load this request.")} />
    );
  }
  const e = entry.data;
  const canContent = rights.has("logs.content.view");
  return (
    <Tabs value={tab} onValueChange={setTab}>
      <Tabs.List aria-label={t("logs.inspector.title", "Request")}>
        <Tabs.Tab value="overview">{t("logs.inspector.overview", "Overview")}</Tabs.Tab>
        <Tabs.Tab value="request">{t("logs.inspector.request", "Request")}</Tabs.Tab>
        <Tabs.Tab value="reply">{t("logs.inspector.reply", "Reply")}</Tabs.Tab>
        <Tabs.Tab value="raw">{t("logs.inspector.raw", "Raw")}</Tabs.Tab>
      </Tabs.List>
      <Tabs.Panel value="overview">
        <Overview org={org} project={project} e={e} keyName={keyName} onFilter={onFilter} />
      </Tabs.Panel>
      <Tabs.Panel value="request">
        {canContent ? <RequestTab e={e} Conversation={conversation} Decision={loaded} /> : <NoRight org={org} project={project} />}
      </Tabs.Panel>
      <Tabs.Panel value="reply">
        {canContent ? <ReplyTab e={e} Conversation={conversation} Answers={loaded?.DecisionAnswers} /> : <NoRight org={org} project={project} />}
      </Tabs.Panel>
      <Tabs.Panel value="raw">
        <RawTab e={e} canContent={canContent} />
      </Tabs.Panel>
    </Tabs>
  );
}

function NoRight({ org, project }: { org: string; project: string }) {
  const needs = useNeedsRight(org, project);
  return <Empty size="sm" title={t("logs.inspector.noContentRight", "You can't see request content")} description={needs("logs.content.view")} />;
}

function useModelName(org: string, project: string) {
  const catalogue = useQuery(catalogueQuery(org, project));
  return (provider: string, model: string) => catalogue.data?.find((m) => m.provider === provider && m.model_id === model)?.effective.display_name || model;
}

const known = (n: number | null | undefined): n is number => typeof n === "number" && Number.isFinite(n);

const STATUS_OF_KIND: Record<string, readonly number[]> = {
  invalid_request: [400],
  authentication: [401],
  permission_denied: [403],
  not_found: [404],
  request_too_large: [413],
  rate_limited: [429],
  client_disconnected: [499],
  timeout: [408, 504],
  overloaded: [529],
};

const restatesStatus = (kind: string, status: number) => !!STATUS_OF_KIND[kind]?.includes(status);

function Long({ children, mono }: { children: string; mono?: boolean }) {
  return (
    <Text truncate mono={mono} variant={mono ? "small" : "body"}>
      {children}
    </Text>
  );
}

function Named({ name, id }: { name: string; id: string }) {
  if (name === id) return <Long mono>{id}</Long>;
  return (
    <span className="flex min-w-0 items-baseline gap-8">
      <span className="shrink-0">{name}</span>
      <Text mono variant="small" tone="secondary" truncate>
        {id}
      </Text>
    </span>
  );
}

// The session, prompt and agent of the client app that sent the request, each a filter away from the requests it shares them with.
function ClientSessionSection({ session: c, onFilter }: { session: LogClientSessionView; onFilter: (filter: InspectorFilter) => void }) {
  const only = (filter: InspectorFilter) => () => onFilter({ client_prompt: undefined, client_agent: undefined, ...filter });
  return (
    <Section title={t("logs.inspector.session", "Session")} spacing="none">
      <KeyValue
        layout="stacked"
        className="-my-8 grid grid-cols-1 gap-x-32 sm:grid-cols-2"
        items={[
          {
            label: t("logs.filter.session", "Session"),
            value: (
              <Filtered label={t("logs.inspector.onlySession", "Show only this session's requests")} onFilter={only({ client_session: c.id })}>
                <Long mono>{c.id}</Long>
              </Filtered>
            ),
            copy: c.id,
          },
          ...(c.request_class ? [{ label: t("logs.filter.requestKind", "Request kind"), value: requestClassLabel(c.request_class) }] : []),
          ...(c.prompt_id
            ? [
                {
                  label: t("logs.filter.userPrompt", "User prompt"),
                  value: (
                    <Filtered
                      label={t("logs.inspector.onlyUserPrompt", "Show only the requests of this user prompt")}
                      onFilter={only({ client_session: c.id, client_prompt: c.prompt_id })}
                    >
                      <Long mono>{c.prompt_id}</Long>
                    </Filtered>
                  ),
                  copy: c.prompt_id,
                },
              ]
            : []),
          {
            label: t("logs.filter.agent", "Agent"),
            value: c.agent_id ? (
              <Filtered
                label={t("logs.inspector.onlyAgent", "Show only this agent's requests")}
                onFilter={only({ client_session: c.id, client_agent: c.agent_id })}
              >
                <Named name={c.agent_type ?? c.agent_id} id={c.agent_id} />
              </Filtered>
            ) : (
              agentLabel(null, null)
            ),
          },
          ...(c.parent_agent_id
            ? [
                {
                  label: t("logs.inspector.startedBy", "Started by"),
                  value: (
                    <Filtered
                      label={t("logs.inspector.onlyParentAgent", "Show only the requests of the agent that started it")}
                      onFilter={only({ client_session: c.id, client_agent: c.parent_agent_id })}
                    >
                      <Long mono>{c.parent_agent_id}</Long>
                    </Filtered>
                  ),
                },
              ]
            : []),
        ]}
      />
    </Section>
  );
}

// A value with a button that narrows the list to the requests that share it.
function Filtered({ children, label, onFilter }: { children: ReactNode; label: string; onFilter: () => void }) {
  return (
    <span className="flex min-w-0 items-center gap-4">
      <span className="flex min-w-0">{children}</span>
      <Button size="xs" variant="ghost" icon={icons.filter} aria-label={label} onClick={onFilter} />
    </span>
  );
}

// Where the inspector's values open: a model's sheet, an alias's route editor, a key's or a
// sender's sheet. Nothing for a target that is gone or that the person may not open.
function useTargets(org: string, project: string, e: LogEntryView, keyName: (id: string) => string) {
  const rights = useProjectRights(org, project);
  const catalogue = useQuery({ ...catalogueQuery(org, project), enabled: rights.has("models.view") });
  const aliases = useQuery({ ...aliasesQuery(org, project), enabled: !!e.alias && rights.has("models.view") });
  const user = e.principal_kind !== "service_account";
  const members = useQuery({ ...projectMembersQuery(org, project), enabled: user && rights.has("project.members.view") });
  const accounts = useQuery({ ...serviceAccountsQuery(org, project, true), enabled: !user && rights.has("service_accounts.view") });
  const base = `/orgs/${org}/projects/${project}`;
  const model = catalogue.data?.find((m) => m.provider === e.provider && m.model_id === e.model);
  const alias = aliases.data?.find((a) => a.name === e.alias);
  const sender = user ? members.data?.some((m) => m.user.id === e.principal_id) : accounts.data?.some((a) => a.id === e.principal_id);
  return {
    model: model && `${base}/models?model=${model.id}`,
    alias: alias && `${base}/models/aliases/${alias.id}`,
    // The keys the log page lists, archived ones included, are the ones the person may open.
    key: e.key_id && keyName(e.key_id) !== e.key_id ? `${base}/keys?key=${e.key_id}` : undefined,
    sender: sender ? (user ? `${base}/members?member=${e.principal_id}` : `${base}/service-accounts?account=${e.principal_id}`) : undefined,
    source: e.source_id && rights.has("sources.view") ? `${base}/sources?source=${e.source_id}` : undefined,
    prompt: e.prompt && rights.has("prompts.view") ? `${base}/prompts?prompt=${e.prompt.id}` : undefined,
    eval: e.eval_run_id && rights.has("evals.view") ? `${base}/evals?eval=${e.eval_run_id}` : undefined,
    log: (id: string) => `${base}/logs?log=${id}`,
  };
}

const ELSE = "else";

export function labelDetail(l: RouteLabelView): string {
  const model = l.model ?? t("logs.inspector.removedDecider", "A removed decision model");
  if (l.label === ELSE && l.unclassified) return unclassifiedLabel[l.unclassified]();
  if (l.cached) return t("logs.inspector.labelCached", "{model}, as an earlier request with the same text", { model });
  const duration = seconds(l.duration_ms);
  return typeof l.probability === "number"
    ? t("logs.inspector.labelSure", "{model}, {percent} sure, in {duration}", { model, percent: formatPercent(l.probability / 100), duration })
    : t("logs.inspector.labelIn", "{model}, in {duration}", { model, duration });
}

function Opens({ href, children, mono }: { href: string | undefined; children: string; mono?: boolean }) {
  const text = <Long {...(mono ? { mono } : {})}>{children}</Long>;
  return href ? (
    <Link href={href} className="flex min-w-0">
      {text}
    </Link>
  ) : (
    text
  );
}

function Overview({
  org,
  project,
  e,
  keyName,
  onFilter,
}: {
  org: string;
  project: string;
  e: LogEntryView;
  keyName: (id: string) => string;
  onFilter: (filter: InspectorFilter) => void;
}) {
  const partyName = usePartyName(org, project);
  const modelName = useModelName(org, project);
  const targets = useTargets(org, project, e, keyName);
  const sources = useSourceNames(org, project);
  const groupNames = useGroupNames(org);
  const only = (filter: InspectorFilter) => () => onFilter(filter);
  const providers = useProviders(org);
  const u = e.usage;
  const tokensIn = inputTokens(u);
  const used = totalTokens(u) > 0;
  const principal = partyName({ kind: e.principal_kind === "service_account" ? "service_account" : "user", id: e.principal_id });
  const name = modelName(e.provider, e.model);
  const sp = e.stream ? e.stream_progress : undefined;
  const message = logMessage(useGatewayErrors(), e.error_message, e.provider, providers.name);
  const embeddings = isEmbedding(e);
  const share = embeddings || isRerank(e) ? null : cachedShare(u);
  const unmarked = sentWithoutBreakpoint(e);
  const caching = [
    ...(share !== null ? [{ label: t("logs.inspector.cachedShare", "Read from the cache"), value: formatPercent(share) }] : []),
    ...(known(e.cache_breakpoints) ? [{ label: t("logs.inspector.cacheBreakpoints", "Cache breakpoints"), value: formatNumber(e.cache_breakpoints) }] : []),
    ...(e.response_cache ? [{ label: t("logs.inspector.responseCache", "Response cache"), value: responseCacheLabel(e.response_cache) }] : []),
  ];
  const answer = Math.max(0, u.output_tokens - u.reasoning_tokens);
  const timing = [
    ...(known(e.request_upload_us) ? [{ label: t("logs.inspector.requestUpload", "Request upload"), value: microseconds(e.request_upload_us) }] : []),
    ...(known(e.overhead_us) ? [{ label: t("logs.inspector.overhead", "Kaeso overhead"), value: microseconds(e.overhead_us) }] : []),
    ...(sp && known(sp.processing_us) ? [{ label: t("logs.inspector.streamProcessing", "Stream processing"), value: microseconds(sp.processing_us) }] : []),
  ];
  return (
    <div className="mt-24 flex flex-col gap-32">
      {e.source === "observed" && (
        <Banner tone="info" title={t("logs.inspector.observed", "Observed, not routed")}>
          {t(
            "logs.inspector.observedHint",
            "{source} reported this request; it went straight to the provider, so Kaeso logged and counted it but couldn't route, limit or stop it.",
            { source: e.source_id ? sources.name(e.source_id) : t("project.analytics.aSource", "A source") },
          )}
        </Banner>
      )}
      {!e.has_content && (
        <Text variant="small" tone="secondary">
          {e.source === "observed"
            ? t("logs.inspector.observedNoContent", "Content not kept: the source keeps none, or its client sent none.")
            : t(
                "logs.inspector.notLoggedNote",
                "Content not logged: logging was off for the organization or the project, or the content has passed its retention.",
              )}
        </Text>
      )}
      {e.error_kind && (
        <Section title={t("logs.inspector.outcome", "Outcome")} spacing="none">
          <div className="-my-8 flex flex-col">
            <KeyValue
              layout="stacked"
              className="grid grid-cols-1 gap-x-32 sm:grid-cols-2"
              items={[
                {
                  label: common.status(),
                  value: (
                    <Filtered label={t("logs.inspector.onlyStatus", "Show only requests with this status")} onFilter={only({ status: e.status })}>
                      <StatusCode code={e.status} showText />
                    </Filtered>
                  ),
                },
                ...(restatesStatus(e.error_kind, e.status) ? [] : [{ label: t("logs.inspector.error", "Error"), value: errorKindLabel(e.error_kind) }]),
              ]}
            />
            {message && (
              <KeyValue
                layout="stacked"
                items={[
                  {
                    label: message.provider
                      ? t("logs.inspector.messageFrom", "Message from {provider}", { provider: message.provider })
                      : t("logs.inspector.message", "Message"),
                    value: <CodeText text={message.text} />,
                    wrap: true,
                  },
                ]}
              />
            )}
          </div>
        </Section>
      )}
      <StatGroup aria-label={t("logs.inspector.summary", "Summary")}>
        <Stat
          variant="tile"
          label={t("logs.column.duration", "Duration")}
          value={known(e.duration_ms) ? seconds(e.duration_ms) : "—"}
          detail={
            <Tooltip content={formatDate(e.started_at, { time: true, seconds: true })}>
              <time dateTime={e.started_at}>{startedLabel(e.started_at)}</time>
            </Tooltip>
          }
        />
        <Stat
          variant="tile"
          label={t("logs.column.firstByte", "First byte")}
          value={known(e.ttfb_ms) ? seconds(e.ttfb_ms) : "—"}
          detail={known(e.ttfb_ms) ? t("logs.inspector.fromProvider", "From the provider") : t("logs.inspector.noneArrived", "None arrived")}
        />
        <Stat
          variant="tile"
          label={common.tokens()}
          value={formatNumber(totalTokens(u))}
          detail={
            !used
              ? t("logs.inspector.noneCounted", "None counted")
              : u.reasoning_tokens
                ? t("logs.inspector.tokensInOutReasoning", "{input} in · {output} out · {reasoning} reasoning", {
                    input: formatNumber(tokensIn),
                    output: formatNumber(answer),
                    reasoning: formatNumber(u.reasoning_tokens),
                  })
                : t("logs.inspector.tokensInOut", "{input} in · {output} out", { input: formatNumber(tokensIn), output: formatNumber(u.output_tokens) })
          }
        />
        <Stat
          variant="tile"
          label={common.cost()}
          value={e.cost_known ? shownCost(e).money.cost(shownCost(e).amount) : t("kaeso.usage.costUnknown", "Unknown")}
          detail={
            e.cost_basis === "none"
              ? t("logs.inspector.notBilled", "Not billed")
              : !e.cost_known
                ? e.endpoint.endsWith("/expired")
                  ? t("logs.inspector.costUnasked", "Kaeso couldn't ask the provider how the job ended")
                  : t("logs.inspector.costUnknown", "No price for what it made")
                : e.cost_basis === "measured"
                  ? t("logs.inspector.costMeasured", "From the audio's length, which Kaeso read from the file")
                  : e.cost_basis === "source"
                    ? e.source === "observed"
                      ? t("logs.inspector.costFromSource", "As the source reported it; Kaeso has no price for the model")
                      : t("logs.inspector.costFromProvider", "As the provider reported it; Kaeso has no price that matches")
                    : u.estimated
                      ? t("logs.inspector.estimated", "Estimated")
                      : undefined
          }
        />
      </StatGroup>
      {(known(e.ttfb_ms) || timing.length > 0) && (
        <Section title={t("logs.inspector.timing", "Timing")} spacing="none">
          <div className="flex flex-col gap-16">
            {known(e.ttfb_ms) && known(e.duration_ms) && <RequestTimeline ttfbMs={e.ttfb_ms} totalMs={e.duration_ms} className="w-full" />}
            {timing.length > 0 && <KeyValue layout="stacked" className="-my-8 grid grid-cols-2 gap-x-32" items={timing} />}
          </div>
        </Section>
      )}
      <Section title={t("logs.inspector.route", "Route")} spacing="none">
        <KeyValue
          layout="stacked"
          className="-my-8 grid grid-cols-1 gap-x-32 sm:grid-cols-2"
          items={[
            {
              label: t("logs.inspector.format", "Format"),
              value:
                !e.egress_dialect || e.ingress_dialect === e.egress_dialect ? (
                  dialectLabel(e.ingress_dialect)
                ) : (
                  <Long>{`${dialectLabel(e.ingress_dialect)} → ${dialectLabel(e.egress_dialect)}`}</Long>
                ),
            },
            {
              label:
                e.requested_model === e.model
                  ? common.model()
                  : t("logs.inspector.modelRequestedAs", "Model, requested as {model}", { model: e.requested_model }),
              value: e.model ? (
                <Filtered label={t("logs.inspector.onlyModel", "Show only requests to this model")} onFilter={only({ model: e.model, provider: e.provider })}>
                  {targets.model ? (
                    <Link href={targets.model} className="min-w-0">
                      <Named name={name} id={e.model} />
                    </Link>
                  ) : (
                    <Named name={name} id={e.model} />
                  )}
                </Filtered>
              ) : (
                "—"
              ),
            },
            {
              label: common.provider(),
              value: e.provider ? <ProviderBadge provider={e.provider} name={providers.name(e.provider)} withName size="sm" /> : "—",
            },
            ...(e.reasoning_effort ? [{ label: t("logs.param.reasoningEffort", "Reasoning effort"), value: <Long mono>{e.reasoning_effort}</Long> }] : []),
            ...(e.media
              ? [
                  {
                    label: mediaLabel(e.media.unit),
                    value: (
                      <span className="flex min-w-0 flex-col">
                        <Text>{mediaCount(e.media)}</Text>
                        {e.media.detail && (
                          <Text variant="small" tone="secondary">
                            {e.media.detail}
                          </Text>
                        )}
                      </span>
                    ),
                  },
                ]
              : []),
            ...(e.alias
              ? [
                  {
                    label: t("logs.inspector.alias", "Alias"),
                    value: (
                      <Filtered label={t("logs.inspector.onlyAlias", "Show only requests to this alias")} onFilter={only({ alias: e.alias })}>
                        <Opens href={targets.alias} mono>
                          {e.alias}
                        </Opens>
                      </Filtered>
                    ),
                  },
                ]
              : []),
            ...e.agent_tripped.map((x) => ({
              label: t("logs.inspector.agentProtection", "Agent protection"),
              value: <Text variant="small">{trippedText(x)}</Text>,
            })),
            ...e.route_labels.map((l) => ({
              label: t("logs.inspector.routeLabel", "Route label"),
              value: (
                <span className="flex min-w-0 flex-col gap-4">
                  <Filtered label={t("logs.inspector.onlyLabel", "Show only requests with this label")} onFilter={only({ route_label: l.label })}>
                    {l.label === ELSE ? <Long>{t("logs.routeLabel.else", "Else")}</Long> : <Long mono>{l.label}</Long>}
                  </Filtered>
                  <Text variant="small" tone="secondary">
                    {labelDetail(l)}
                  </Text>
                  {l.request_id && (
                    <Link href={targets.log(l.request_id)} className="flex min-w-0">
                      <Text variant="small">{t("logs.inspector.openDecision", "Open the decision request")}</Text>
                    </Link>
                  )}
                </span>
              ),
            })),
            ...(e.prompt
              ? [
                  {
                    label: t("logs.inspector.prompt", "Prompt"),
                    value: (
                      <Filtered
                        label={t("logs.inspector.onlyPrompt", "Show only requests with this prompt version")}
                        onFilter={only({ prompt: e.prompt.id, prompt_version: e.prompt.version })}
                      >
                        <Opens href={targets.prompt} mono>
                          {t("logs.inspector.promptVersion", "{name} v{version}", { name: e.prompt.name, version: e.prompt.version })}
                        </Opens>
                      </Filtered>
                    ),
                  },
                ]
              : []),
            ...(e.line
              ? [
                  {
                    label: t("logs.inspector.line", "Model line"),
                    value: <Long mono>{e.line}</Long>,
                  },
                ]
              : []),
            ...(e.fallbacks.length > 0
              ? [
                  {
                    label: t("logs.inspector.triedFirst", "Tried first"),
                    value: (
                      <span className="flex min-w-0 flex-col gap-4">
                        {e.fallbacks.map((f, i) => (
                          <span key={`${i}-${f.catalogue_model_id}`} className="flex min-w-0 flex-col">
                            <span className="flex min-w-0 items-center gap-8">
                              <StatusCode code={f.status} />
                              <Long mono>{f.model}</Long>
                            </span>
                            <Text variant="small" tone="secondary">
                              {f.skipped
                                ? t("logs.inspector.skippedRecently", "Skipped; it failed moments ago")
                                : f.retried
                                  ? t("logs.inspector.failedTriedAgain", "Failed after {duration}; tried again", { duration: seconds(f.duration_ms) })
                                  : t("logs.inspector.failedAfter", "Failed after {duration}", { duration: seconds(f.duration_ms) })}
                            </Text>
                          </span>
                        ))}
                      </span>
                    ),
                  },
                ]
              : []),
            ...e.route_choices.map((c) => ({
              label: t("logs.inspector.routeChose", "Route chose"),
              value: (
                <span className="flex min-w-0 flex-col gap-4">
                  <Text variant="small">
                    {c.explored
                      ? t("logs.inspector.choseToMeasure", "{by}: branch {n}, tried to be measured", { by: byLabel[c.by](), n: formatNumber(c.branch + 1) })
                      : t("logs.inspector.choseBranch", "{by}: branch {n}", { by: byLabel[c.by](), n: formatNumber(c.branch + 1) })}
                  </Text>
                  {c.branches.map((b, i) => (
                    <Text key={`${c.path}-${i}`} variant="small" tone="secondary">
                      {t("logs.inspector.choseNumber", "Branch {n}, {model}: {number}", {
                        n: formatNumber(i + 1),
                        model: b.model ?? "—",
                        number: bestNumber(c.by, b),
                      })}
                    </Text>
                  ))}
                </span>
              ),
            })),
            ...(e.search_cap
              ? [
                  {
                    label: t("logs.inspector.searchCap", "Web searches"),
                    value: t("logs.inspector.searchCapSet", "Capped by Kaeso at {count, plural, one {# search} other {# searches}} for the spend budget", {
                      count: e.search_cap,
                    }),
                  },
                ]
              : []),
            {
              label: t("logs.inspector.upstreamRequest", "Upstream request"),
              value: e.upstream_request_id ? <Long mono>{e.upstream_request_id}</Long> : "—",
              ...(e.upstream_request_id ? { copy: e.upstream_request_id } : {}),
            },
          ]}
        />
      </Section>
      <Section title={t("logs.inspector.sentBy", "Sent by")} spacing="none">
        <KeyValue
          layout="stacked"
          className="-my-8 grid grid-cols-1 gap-x-32 sm:grid-cols-2"
          items={[
            {
              label: e.principal_kind === "service_account" ? t("logs.inspector.serviceAccount", "Service account") : t("logs.filter.member", "Member"),
              value: (
                <Filtered
                  label={t("logs.inspector.onlySender", "Show only requests from this sender")}
                  onFilter={only({ member: `${e.principal_kind === "service_account" ? "sa" : "user"}:${e.principal_id}` })}
                >
                  <Opens href={targets.sender}>{principal}</Opens>
                </Filtered>
              ),
            },
            ...e.groups.map((g) => ({
              label: t("logs.filter.group", "Group"),
              value: (
                <Filtered label={t("logs.inspector.onlyGroup", "Show only requests from this group")} onFilter={only({ group: g })}>
                  <Long>{groupNames.name(g)}</Long>
                </Filtered>
              ),
            })),
            e.source_id
              ? {
                  label: t("logs.filter.reportedBy", "Reported by"),
                  value: (
                    <Filtered label={t("logs.inspector.onlySource", "Show only requests this source reported")} onFilter={only({ source_id: e.source_id })}>
                      {targets.source ? (
                        <Link href={targets.source} className="flex min-w-0">
                          <ReportedBy source={sources.source(e.source_id)} />
                        </Link>
                      ) : (
                        <ReportedBy source={sources.source(e.source_id)} />
                      )}
                    </Filtered>
                  ),
                }
              : e.source === "observed"
                ? { label: t("logs.filter.reportedBy", "Reported by"), value: <ReportedBy source={undefined} /> }
                : e.source === "playground"
                  ? { label: t("logs.filter.source", "Source"), value: t("logs.source.playground", "Playground") }
                  : e.source === "route"
                    ? {
                        label: t("logs.filter.source", "Source"),
                        value: e.routed_for ? (
                          <Opens href={targets.log(e.routed_for)}>{t("logs.inspector.labelledFor", "A route labelling another request")}</Opens>
                        ) : (
                          t("logs.source.route", "Route")
                        ),
                      }
                    : e.source === "eval"
                      ? {
                          label: t("logs.filter.source", "Source"),
                          value: targets.eval ? <Opens href={targets.eval}>{t("logs.source.eval", "Eval")}</Opens> : t("logs.source.eval", "Eval"),
                        }
                      : {
                          label: t("logs.column.key", "Key"),
                          value: e.key_id ? (
                            <Filtered label={t("logs.inspector.onlyKey", "Show only requests with this key")} onFilter={only({ key: e.key_id })}>
                              <Opens href={targets.key}>{keyName(e.key_id)}</Opens>
                            </Filtered>
                          ) : (
                            "—"
                          ),
                        },
            { label: t("logs.inspector.clientIp", "Client IP"), value: <Long mono>{e.client_ip}</Long> },
            ...(e.client
              ? [
                  {
                    label: t("logs.inspector.client", "Client"),
                    value: e.client_version ? `${clientLabel(e.client)} ${e.client_version}` : clientLabel(e.client),
                  },
                ]
              : []),
            ...(e.repository
              ? [
                  {
                    label: t("logs.inspector.repository", "Repository"),
                    value: (
                      <Filtered
                        label={t("logs.inspector.onlyRepository", "Show only requests from this repository")}
                        onFilter={only({ repository: e.repository })}
                      >
                        <Long mono>{e.repository}</Long>
                      </Filtered>
                    ),
                    copy: e.repository,
                  },
                ]
              : []),
            ...(e.branch
              ? [
                  {
                    label: t("logs.inspector.branch", "Branch"),
                    value: (
                      <Filtered label={t("logs.inspector.onlyBranch", "Show only requests from this branch")} onFilter={only({ branch: e.branch })}>
                        <Long mono>{e.branch}</Long>
                      </Filtered>
                    ),
                    copy: e.branch,
                  },
                ]
              : []),
            {
              label: t("logs.column.userAgent", "User agent"),
              value: e.user_agent ? <Named name={describeUserAgent(e.user_agent)} id={e.user_agent} /> : "—",
              ...(e.user_agent ? { copy: e.user_agent } : {}),
            },
            ...(e.tags.length
              ? [
                  {
                    label: t("logs.inspector.tags", "Tags"),
                    span: "row" as const,
                    value: (
                      <span className="flex flex-wrap gap-4">
                        {e.tags.map((tag) => (
                          <Tag key={tag} size="sm" onClick={only({ tag })} aria-label={t("logs.inspector.onlyTag", "Show only requests tagged {tag}", { tag })}>
                            {tag}
                          </Tag>
                        ))}
                      </span>
                    ),
                  },
                ]
              : []),
          ]}
        />
      </Section>
      {e.client_session && <ClientSessionSection session={e.client_session} onFilter={onFilter} />}
      <FeedbackSection org={org} project={project} e={e} keyName={keyName} />
      {e.guardrails.length > 0 && (
        <Section title={t("logs.inspector.guardrails", "Guardrails")} spacing="none">
          <KeyValue
            layout="stacked"
            className="-my-8 grid grid-cols-1 gap-x-32 sm:grid-cols-2"
            items={e.guardrails.map((g) => ({
              label: g.name,
              value: (
                <span className="flex min-w-0 flex-col">
                  <Text>
                    {t("logs.inspector.guardrailRun", "{phase}: {action} in {duration}", {
                      phase: guardrailPhaseLabel(g.phase),
                      action: guardrailActionLabel(g.action),
                      duration: seconds(g.duration_ms),
                    })}
                  </Text>
                  {g.category && (
                    <Text variant="small" tone="secondary">
                      {t("logs.inspector.guardrailCategory", "Category {category}", { category: g.category })}
                    </Text>
                  )}
                  {Object.keys(g.found).length > 0 && (
                    <Text variant="small" tone="secondary">
                      {t("logs.inspector.guardrailFound", "Found {what}", {
                        what: Object.entries(g.found)
                          .map(([k, n]) => foundLabel(k, n))
                          .join(t("orgHome.listSeparator", ", ")),
                      })}
                    </Text>
                  )}
                  {g.failure && (
                    <Text variant="small" tone="secondary">
                      {g.status ? `${guardrailFailureLabel(g.failure)} (${g.status})` : guardrailFailureLabel(g.failure)}
                    </Text>
                  )}
                </span>
              ),
            }))}
          />
        </Section>
      )}
      {sp && (
        <Section title={t("logs.inspector.stream", "Stream")} spacing="none">
          <KeyValue
            layout="stacked"
            className="-my-8 grid grid-cols-2 gap-x-32 sm:grid-cols-4"
            items={[
              { label: t("logs.inspector.events", "Events"), value: formatNumber(sp.events) },
              { label: t("logs.inspector.bytesSent", "Bytes sent"), value: formatBytes(sp.bytes) },
              { label: t("logs.inspector.firstByteSent", "First byte sent"), value: known(sp.first_byte_ms) ? seconds(sp.first_byte_ms) : common.none() },
              { label: t("logs.inspector.keepalives", "Keepalives"), value: formatNumber(sp.keepalives) },
            ]}
          />
        </Section>
      )}
      {used && (
        <Section
          title={t("logs.inspector.usage", "Usage")}
          spacing="none"
          actions={
            u.estimated || unmarked ? (
              <div className="flex gap-8">
                {unmarked && <Badge tone="warning">{t("logs.inspector.noBreakpoint", "No cache breakpoint")}</Badge>}
                {u.estimated && <Badge tone="warning">{t("logs.inspector.estimated", "Estimated")}</Badge>}
              </div>
            ) : undefined
          }
        >
          <div className="flex flex-col gap-16">
            {u.estimated && (
              <Text variant="small" tone="secondary">
                {t("logs.inspector.estimatedHint", "The stream ended before the provider's final count; cost and limits use these numbers.")}
              </Text>
            )}
            {unmarked && (
              <Text variant="small" tone="secondary">
                <CodeText
                  text={t(
                    "logs.inspector.noBreakpointHint",
                    "Sent without `cache_control`, and nothing was read from or written to the cache; Anthropic caches only the prompt a request marks.",
                  )}
                />
              </Text>
            )}
            <UsageBreakdown
              tokens={
                embeddings
                  ? { input: u.input_tokens }
                  : {
                      input: u.input_tokens,
                      cacheRead: u.cache_read_tokens,
                      cacheWrite: u.cache_write_tokens,
                      output: answer,
                      reasoning: u.reasoning_tokens,
                    }
              }
            />
            {caching.length > 0 && <KeyValue layout="stacked" className="-my-8 grid grid-cols-1 gap-x-32 sm:grid-cols-2" items={caching} />}
          </div>
        </Section>
      )}
    </div>
  );
}

function TabHeader({ children, control }: { children: ReactNode; control?: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-16 gap-y-12">
      <div className="flex min-w-0 flex-1 basis-280 items-baseline gap-8">{children}</div>
      {control && <div className="flex shrink-0 items-center">{control}</div>}
    </div>
  );
}

type ConversationView = ConversationModule["default"] | undefined;

function RequestTab({ e, Conversation, Decision }: { e: LogEntryView; Conversation: ConversationView; Decision: ConversationModule | undefined }) {
  const [raw, setRaw] = useState(false);
  const body = e.content?.request as unknown;
  // Kept media is megabytes of base64: reading it again on every render would decode it anew and restart players.
  const view = useMemo(() => requestView(e.ingress_dialect, body), [e.ingress_dialect, body]);
  const media = useMemo(() => collectMedia(body), [body]);
  const readable = useMemo(() => forReading(body), [body]);
  const modelApi = useModelApiOrigin();
  const curl = useMemo(() => curlCommand(e, modelApi), [e, modelApi]);
  if (!e.content) return <NotLogged observed={e.source === "observed"} />;
  const embeddings = embeddingsView(e.ingress_dialect, body);
  const decision = decisionView(e.ingress_dialect, body);
  const mapped = !!(view || embeddings || decision);
  return (
    <div className="mt-24 flex flex-col gap-24">
      <TabHeader
        control={
          (mapped || curl) && (
            <span className="flex items-center gap-12">
              {mapped && <Switch size="sm" label={t("logs.inspector.showRaw", "Show raw")} checked={raw} onCheckedChange={setRaw} />}
              {curl && <CopyButton value={curl} variant="secondary" label={t("logs.inspector.copyCurl", "Copy as curl")} />}
            </span>
          )
        }
      >
        <Text variant="small" tone="secondary">
          {t("logs.inspector.requestAsSent", "The app's body as sent, in {format}.", { format: dialectLabel(e.ingress_dialect) })}
        </Text>
      </TabHeader>
      {raw || !mapped ? (
        <>
          {!mapped && <MediaList media={media} />}
          <JsonView value={readable} defaultDepth={4} />
        </>
      ) : decision ? (
        <DecisionRequest decision={decision} parts={Decision} />
      ) : embeddings ? (
        <Text>{t("logs.inspector.inputsEmbedded", "{count, plural, one {# input embedded.} other {# inputs embedded.}}", { count: embeddings.inputs })}</Text>
      ) : (
        view &&
        (Conversation ? (
          <>
            <Conversation messages={view.messages} />
            {view.tools.length > 0 && (
              <Collapsible
                title={t("logs.inspector.tools", "Tools")}
                hint={t("logs.inspector.toolCount", "{count, plural, one {# tool} other {# tools}}", { count: view.tools.length })}
              >
                <div className="flex flex-col gap-16">
                  {view.tools.map((tool, i) => (
                    <div key={`${tool.name}-${i}`} className="flex flex-col gap-8">
                      <Text mono weight="medium">
                        {tool.name}
                      </Text>
                      {tool.description && (
                        <Text variant="small" tone="secondary">
                          {tool.description}
                        </Text>
                      )}
                      {tool.schema !== undefined && <JsonView value={tool.schema} defaultDepth={2} />}
                    </div>
                  ))}
                </div>
              </Collapsible>
            )}
            {view.params.length > 0 && (
              <Section title={t("logs.inspector.parameters", "Parameters")} spacing="none">
                <KeyValue
                  layout="stacked"
                  className="-my-8 grid grid-cols-2 gap-x-32 sm:grid-cols-3"
                  items={view.params.map((p) => ({ label: p.label, value: <Long mono>{p.value}</Long> }))}
                />
              </Section>
            )}
          </>
        ) : (
          <ConversationPending messages={view.messages.length} />
        ))
      )}
    </div>
  );
}

type AnswersView = ConversationModule["DecisionAnswers"] | undefined;

function DecisionRequest({ decision, parts }: { decision: DecisionView; parts: ConversationModule | undefined }) {
  const state = useMemo(() => forReading(decision.state), [decision.state]);
  return (
    <>
      <Section title={t("logs.decision.state", "What the questions are about")} spacing="none">
        {typeof decision.state !== "string" ? (
          <JsonView value={state} defaultDepth={3} />
        ) : parts ? (
          <parts.DecisionState text={decision.state} />
        ) : (
          <ConversationPending messages={1} />
        )}
      </Section>
      <Section title={t("logs.decision.questions", "Questions")} spacing="none">
        {parts ? <parts.DecisionQuestions questions={decision.questions} /> : <ConversationPending messages={decision.questions.length} />}
      </Section>
    </>
  );
}

function DecisionReply({
  e,
  decided,
  readable,
  Answers,
}: {
  e: LogEntryView;
  decided: NonNullable<ReturnType<typeof decisionAnswers>>;
  readable: unknown;
  Answers: AnswersView;
}) {
  const [raw, setRaw] = useState(false);
  const asked = useMemo(() => decisionView(e.ingress_dialect, e.content?.request as unknown), [e.ingress_dialect, e.content?.request]);
  const questions = asked?.questions ?? decided.answers.map((a) => ({ kind: a.kind === "refusal" ? ("predicate" as const) : a.kind }));
  return (
    <div className="mt-24 flex flex-col gap-24">
      <TabHeader control={<Switch size="sm" label={t("logs.inspector.showRaw", "Show raw")} checked={raw} onCheckedChange={setRaw} />}>
        <Text variant="small" tone="secondary">
          {t("logs.decision.replyHint", "Each answer with its probabilities, in the order the questions were asked.")}
        </Text>
      </TabHeader>
      {raw ? (
        <JsonView value={readable} defaultDepth={4} />
      ) : Answers ? (
        <Answers questions={questions} answers={decided.answers} />
      ) : (
        <ConversationPending messages={questions.length} />
      )}
    </div>
  );
}

function ReplyTab({ e, Conversation, Answers }: { e: LogEntryView; Conversation: ConversationView; Answers: AnswersView }) {
  const [raw, setRaw] = useState(false);
  const reply = e.content?.reply as unknown;
  const view = useMemo(() => replyView(reply), [reply]);
  const media = useMemo(() => collectMedia(reply), [reply]);
  const readable = useMemo(() => forReading(reply), [reply]);
  if (!e.content) return <NotLogged observed={e.source === "observed"} />;
  if (isEmbedding(e)) {
    return (
      <div className="mt-24">
        <Empty
          size="sm"
          title={t("logs.inspector.noVectors", "Vectors aren't kept")}
          description={t("logs.inspector.noVectorsHint", "Embedding replies are numbers only; the log keeps their usage, not the vectors.")}
        />
      </div>
    );
  }
  if (reply === null || reply === undefined) {
    return (
      <div className="mt-24">
        <Empty
          size="sm"
          title={t("logs.inspector.noReply", "No reply")}
          description={
            e.error_kind
              ? t("logs.inspector.failedBeforeReply", "The request failed before a reply arrived.")
              : t("logs.inspector.noReplyStored", "No reply was stored for this request.")
          }
        />
      </div>
    );
  }
  const decided = decisionAnswers(reply);
  if (decided) return <DecisionReply e={e} decided={decided} readable={readable} Answers={Answers} />;
  if (!isKnownReplyForm(reply)) {
    return (
      <div className="mt-24 flex flex-col gap-24">
        <TabHeader>
          <Text variant="small" tone="secondary">
            {t("logs.inspector.replyUnknownFormat", "This reply was logged in a format this console can't read yet; it's shown as stored.")}
          </Text>
        </TabHeader>
        <JsonView value={readable} defaultDepth={4} />
      </div>
    );
  }
  return (
    <div className="mt-24 flex flex-col gap-24">
      <TabHeader control={view && <Switch size="sm" label={t("logs.inspector.showRaw", "Show raw")} checked={raw} onCheckedChange={setRaw} />}>
        {view && (
          <Tag size="sm" className="shrink-0">
            {e.error_kind ? t("logs.inspector.incomplete", "Incomplete") : view.stop}
          </Tag>
        )}
        <Text variant="small" tone="secondary">
          {e.stream
            ? e.error_kind
              ? t(
                  "logs.inspector.replyStreamStopped",
                  "Assembled from the stream until it stopped, in Kaeso's own format, which also keeps what the app's format can't show.",
                )
              : t("logs.inspector.replyStream", "Assembled from the stream in Kaeso's own format, which also keeps what the app's format can't show.")
            : t("logs.inspector.replyOwnFormat", "The reply in Kaeso's own format, which also keeps what the app's format can't show.")}
        </Text>
      </TabHeader>
      {view && !raw && !Conversation ? (
        <ConversationPending messages={1} />
      ) : view && !raw && Conversation ? (
        <>
          <Conversation messages={[{ role: "assistant", content: view.blocks }]} />
          {view.unknown.map((u, i) => (
            <div key={i} className="flex flex-col gap-8">
              <Text variant="small" tone="secondary">
                {t("logs.inspector.keptBlock", "A block kept as it came:")}
              </Text>
              <JsonView value={u} defaultDepth={3} />
            </div>
          ))}
        </>
      ) : (
        <>
          {!view && <MediaList media={media} />}
          <JsonView value={readable} defaultDepth={4} />
        </>
      )}
    </div>
  );
}

function RawTab({ e, canContent }: { e: LogEntryView; canContent: boolean }) {
  const { content, ...meta } = e;
  const request = useMemo(() => JSON.stringify(forReading(content?.request), null, 2), [content?.request]);
  const reply = useMemo(() => JSON.stringify(forReading(content?.reply), null, 2), [content?.reply]);
  return (
    <div className="mt-24 flex flex-col gap-24">
      <TabHeader control={<CopyButton display="inline" value={e.id} label={t("logs.copyRequestId", "Copy request id")} />}>
        <Text variant="small" tone="secondary">
          {t("logs.inspector.rawHint", "The log entry as the API returns it.")}
        </Text>
      </TabHeader>
      <CodeBlock title={t("logs.inspector.metadata", "Metadata")} lang="json" code={JSON.stringify(meta, null, 2)} collapseAfter={0} />
      {canContent && content && (
        <>
          <CodeBlock title={t("logs.inspector.request", "Request")} lang="json" code={request} />
          <CodeBlock title={t("logs.inspector.reply", "Reply")} lang="json" code={reply} />
          {content.prompt_variables != null && (
            <CodeBlock title={t("logs.inspector.promptVariables", "Prompt variables")} lang="json" code={JSON.stringify(content.prompt_variables, null, 2)} />
          )}
        </>
      )}
    </div>
  );
}

function responseCacheLabel(result: NonNullable<LogEntryView["response_cache"]>): string {
  switch (result) {
    case "hit":
      return t("logs.inspector.responseCacheHit", "Answered from the cache, at no provider cost");
    case "miss":
      return t("logs.inspector.responseCacheMiss", "Not in the cache; sent to the provider");
    case "bypass":
      return t("logs.inspector.responseCacheBypass", "Not cacheable, or skipped by the app");
  }
}
