import { timeTaken } from "~/format/time-taken";
import { SummaryFacts } from "~/kaeso/summary-facts";
import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  Badge,
  Banner,
  Button,
  CodeBlock,
  Collapsible,
  CopyButton,
  Empty,
  JsonView,
  KeyValue,
  Link,
  ProviderBadge,
  RequestTimeline,
  Section,
  ShareBar,
  Skeleton,
  StatusCode,
  Switch,
  Tabs,
  Tag,
  Text,
  Tooltip,
  icons,
} from "@logicplanes/kaeso-ui";
import { LoadFailed } from "~/features/org/load-failed";
import { formatBytes, formatDate, formatNumber, formatPercent } from "@logicplanes/kaeso-ui/format";
import { isApiError } from "~/api/errors";
import type { Fields, LogClientSessionView, LogEntryView, RouteLabelView } from "~/api/generated/types";
import { logEntryQuery } from "~/api/queries/logs";
import { keyByIdQuery, projectMemberByIdQuery, serviceAccountByIdQuery } from "~/api/queries/by-id";
import { useModelApiOrigin } from "~/auth/addresses";
import { dialectLabel, errorKindLabel } from "~/format/labels";
import { useProviders } from "~/kaeso/providers";
import { shownCost } from "~/format/currency";
import { curlCommand } from "./curl";
import { describeUserAgent } from "~/format/user-agent";
import { clientLabel, clientName } from "~/format/clients";
import { ClientName } from "~/kaeso/client-name";
import { aliasesQuery, catalogueQuery } from "~/api/queries/models";
import { usePartyName } from "../keys/party";
import { inputTokens, totalTokens } from "~/kaeso/tokens";
import { cachedShare, isEmbedding, isRerank, sentWithoutBreakpoint } from "./columns";
import { ReportedBy } from "../sources/reported-by";
import { NotLogged } from "./not-logged";
import { mediaCount, mediaLabel } from "./media";
import { decisionAnswers, decisionView, embeddingsView, isKnownReplyForm, replyView, requestView, type DecisionView } from "./render";
import { collectMedia, forReading } from "./logged-media";
import { MediaList } from "./kept-media";
import { microseconds, startedLabel } from "./timing";
import { logMessage, useGatewayErrors } from "./messages";
import { CodeText } from "~/kaeso/code-text";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights } from "~/auth/session";
import { orgPath } from "~/shell/pages";
import { FeedbackSection } from "./feedback";
import { agentLabel, requestClassLabel } from "./client-sessions";
import { useGroupNames } from "./groups";
import { useSourceNames } from "../sources/names";
import { useNeedsRight } from "~/auth/needs-right";
import { trippedText } from "./agent-tripped";
import { foundLabel, guardrailActionLabel, guardrailFailureLabel, guardrailPhaseLabel } from "~/format/guardrails";
import { bestNumber, byLabel, unclassifiedLabel } from "../models/route-editor/labels";
import { searchPriceOf } from "../models/search-price";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { Missing } from "~/shell/missing";
import { fetched } from "~/shell/route-file";
import { common } from "~/i18n/common";
import { useModelName, type InspectorFilter } from "./log-inspector";

type ConversationModule = typeof import("./conversation");
let conversationModule: ConversationModule | undefined;
const loadConversation = () => fetched(() => import("./conversation").then((m) => (conversationModule = m)));

/** Asks for the conversation's code again; there once it couldn't be loaded. */
const Again = createContext<(() => void) | undefined>(undefined);

function useConversation() {
  const [mod, setMod] = useState(conversationModule);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    if (mod || failed) return;
    let live = true;
    loadConversation().then(
      (m) => live && setMod(m),
      () => live && setFailed(true),
    );
    return () => {
      live = false;
    };
  }, [mod, failed]);
  return { mod, again: failed ? () => setFailed(false) : undefined };
}

function ConversationPending({ messages }: { messages: number }) {
  const again = useContext(Again);
  if (again) return <Missing size="sm" again={again} />;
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

export function LogBody({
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
  const [tab, setTab] = useState("overview");
  const { mod: loaded, again } = useConversation();
  const conversation = loaded?.default;
  if (entry.isPending) return <Skeleton announce shape="fields" lines={6} />;
  if (entry.isError) {
    return isApiError(entry.error) && entry.error.type === "not_found" ? (
      <Empty
        size="md"
        icon={icons.requestLog}
        title={t("logs.inspector.notFound", "This request doesn't exist or was removed.")}
        actions={
          <Button size="sm" onClick={onClose}>
            {t("logs.inspector.back", "Back to requests")}
          </Button>
        }
      />
    ) : (
      <LoadFailed size="md" query={entry} title={t("logs.inspector.loadFailed", "Couldn't load this request.")} />
    );
  }
  const e = entry.data;
  const canContent = rights.has("logs.content.view");
  return (
    <Again value={again}>
      <Tabs variant="pill" value={tab} onValueChange={setTab}>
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
    </Again>
  );
}

function NoRight({ org, project }: { org: string; project: string }) {
  const needs = useNeedsRight(org, project);
  return (
    <Empty
      size="compact"
      className="mt-16"
      title={t("logs.inspector.noContentRight", "You can't see request content")}
      description={needs("logs.content.view")}
    />
  );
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

function Id({ children }: { children: string }) {
  return (
    <Text mono variant="small">
      {children}
    </Text>
  );
}

function Named({ name, id }: { name: string; id: string }) {
  if (name === id) return <Id>{id}</Id>;
  return (
    <>
      <span className="me-8">{name}</span>
      <Text mono variant="small" tone="secondary" className="inline-block">
        {id}
      </Text>
    </>
  );
}

// The session, prompt and agent of the client app that sent the request, each a filter away from the requests it shares them with.
function ClientSessionSection({ session: c, onFilter }: { session: LogClientSessionView; onFilter: (filter: InspectorFilter) => void }) {
  const only = (filter: InspectorFilter) => () => onFilter({ client_prompt: undefined, client_agent: undefined, ...filter });
  return (
    <Section title={t("logs.inspector.session", "Session")} spacing="none">
      <KeyValue
        items={[
          {
            label: t("logs.filter.session", "Session"),
            value: (
              <Filtered label={t("logs.inspector.onlySession", "Show only this session's requests")} onFilter={only({ client_session: c.id })}>
                {c.id}
              </Filtered>
            ),
            mono: true,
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
                      {c.prompt_id}
                    </Filtered>
                  ),
                  mono: true,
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
                      {c.parent_agent_id}
                    </Filtered>
                  ),
                  mono: true,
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
    <span className="flex min-w-0 items-start gap-4">
      <span className="min-w-0">{children}</span>
      <Button size="xs" variant="ghost" icon={icons.filter} aria-label={label} onClick={onFilter} className="-my-2" />
    </span>
  );
}

// Where the inspector's values open: a model's sheet, an alias's route editor, a key's or a
// sender's sheet. Nothing for a target that is gone or that the person may not open.
function useTargets(org: string, project: string, e: LogEntryView) {
  const rights = useProjectRights(org, project);
  const catalogue = useQuery({ ...catalogueQuery(org, project), enabled: rights.has("models.view") });
  const aliases = useQuery({ ...aliasesQuery(org, project), enabled: !!e.alias && rights.has("models.view") });
  const user = e.principal_kind !== "service_account";
  const member = useQuery({ ...projectMemberByIdQuery(org, project, e.principal_id), enabled: user && rights.has("project.members.view") });
  const account = useQuery({ ...serviceAccountByIdQuery(org, project, e.principal_id), enabled: !user && rights.has("service_accounts.view") });
  const key = useQuery({ ...keyByIdQuery(org, project, e.key_id ?? ""), enabled: !!e.key_id && rights.has("keys.all.view") });
  const base = `/orgs/${org}/projects/${project}`;
  const model = catalogue.data?.find((m) => m.provider === e.provider && m.model_id === e.model);
  const alias = aliases.data?.find((a) => a.name === e.alias);
  const sender = !!(user ? member : account).data?.item;
  return {
    model: model && `${base}/models?model=${model.id}`,
    searchPrice:
      model && rights.has("prices.manage") && !searchPriceOf(model.effective.unit_prices)
        ? `${base}/models?tab=prices&set=${encodeURIComponent(`${model.provider}/${model.model_id}`)}`
        : undefined,
    alias: alias && `${base}/models/aliases/${alias.id}`,
    key: key.data?.item ? `${base}/keys?key=${e.key_id}` : undefined,
    sender: sender ? (user ? `${base}/members?member=${e.principal_id}` : `${base}/service-accounts?account=${e.principal_id}`) : undefined,
    source: e.source_id && rights.has("sources.view") ? `${base}/sources?source=${e.source_id}` : undefined,
    prompt: e.prompt && rights.has("prompts.view") ? `${base}/prompts?prompt=${e.prompt.id}` : undefined,
    eval: e.eval_run_id && rights.has("evals.view") ? `${base}/evals?eval=${e.eval_run_id}` : undefined,
    log: (id: string) => `${base}/logs?log=${id}`,
  };
}

// The providers whose replies can name a rate Kaeso has no price for, `NAMES_RATES` in the gateway's costs.
const NAMES_RATES = new Set(["anthropic", "google", "openai"]);

// Whether the cost is unknown for want of a price per web search: every token had its price and nothing else was counted. `maybe` for a
// provider that may have billed another rate instead. Kaeso caps only the searches it has a price for.
function searchUnpriced(e: LogEntryView): "yes" | "maybe" | null {
  const p = e.prices as Pick<Fields, "input_price" | "output_price" | "input_audio_price"> | null | undefined;
  if (e.cost_known || e.media || e.search_cap || !p?.input_price || !p.output_price || p.input_audio_price) return null;
  return NAMES_RATES.has(e.provider) ? "maybe" : "yes";
}

function missingPrice(unpriced: "yes" | "maybe" | null, setsIt: string | undefined): ReactNode {
  if (unpriced && setsIt) {
    const set = { set: <Link href={setsIt}>{t("models.prices.set", "Set price")}</Link> };
    return unpriced === "yes"
      ? tRich("logs.inspector.searchUnpricedSet", "The model had no price per web search · {set}", set)
      : tRich("logs.inspector.maybeSearchSet", "No price for all it used, such as a web search · {set}", set);
  }
  return unpriced === "yes"
    ? t("logs.inspector.searchUnpriced", "The model had no price per web search")
    : t("logs.inspector.costUnknown", "No price for what it made");
}

const ELSE = "else";

export function labelDetail(l: RouteLabelView): string {
  const model = l.model ?? t("logs.inspector.removedDecider", "A removed decision model");
  if (l.label === ELSE && l.unclassified) return unclassifiedLabel[l.unclassified]();
  if (l.cached) return t("logs.inspector.labelCached", "{model}, as an earlier request with the same text", { model });
  const duration = timeTaken(l.duration_ms);
  return typeof l.probability === "number"
    ? t("logs.inspector.labelSure", "{model}, {percent} sure, in {duration}", { model, percent: formatPercent(l.probability / 100), duration })
    : t("logs.inspector.labelIn", "{model}, in {duration}", { model, duration });
}

function Opens({ href, children }: { href: string | undefined; children: string }) {
  return href ? <Link href={href}>{children}</Link> : children;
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
  const targets = useTargets(org, project, e);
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
  // The key the provider turned down, for someone who can put a new one in its place.
  const replaces = useOrgRights(org).has("provider_credentials.replace");
  const refusedKey = e.error_kind === "authentication" && replaces ? e.billed_to : null;
  const embeddings = isEmbedding(e);
  const share = embeddings || isRerank(e) ? null : cachedShare(u);
  const unmarked = sentWithoutBreakpoint(e);
  const unpriced = searchUnpriced(e);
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
        <Banner title={t("logs.inspector.observed", "Observed, not routed")}>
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
          <KeyValue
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
              ...(message
                ? [
                    {
                      label: message.provider
                        ? t("logs.inspector.messageFrom", "Message from {provider}", { provider: message.provider })
                        : t("logs.inspector.message", "Message"),
                      value: <CodeText text={message.text} />,
                    },
                  ]
                : []),
              ...(refusedKey
                ? [
                    {
                      label: t("logs.inspector.providerKey", "Provider key"),
                      value: <Link href={`${orgPath(org)}/providers?replace=${refusedKey}`}>{t("logs.inspector.replaceKey", "Replace it")}</Link>,
                    },
                  ]
                : []),
            ]}
          />
        </Section>
      )}
      <SummaryFacts
        aria-label={t("logs.inspector.summary", "Summary")}
        items={[
          {
            label: t("logs.column.duration", "Duration"),
            value: known(e.duration_ms) ? timeTaken(e.duration_ms) : "—",
            detail: (
              <Tooltip content={formatDate(e.started_at, { time: true, seconds: true })}>
                <time dateTime={e.started_at}>{startedLabel(e.started_at)}</time>
              </Tooltip>
            ),
          },
          {
            label: t("logs.column.firstByte", "First byte"),
            value: known(e.ttfb_ms) ? timeTaken(e.ttfb_ms) : "—",
            detail: known(e.ttfb_ms) ? t("logs.inspector.fromProvider", "From the provider") : t("logs.inspector.noneArrived", "None arrived"),
          },
          {
            label: common.tokens(),
            value: formatNumber(totalTokens(u)),
            detail: !used
              ? t("logs.inspector.noneCounted", "None counted")
              : u.reasoning_tokens
                ? t("logs.inspector.tokensInOutReasoning", "{input} in · {output} out · {reasoning} reasoning", {
                    input: formatNumber(tokensIn),
                    output: formatNumber(answer),
                    reasoning: formatNumber(u.reasoning_tokens),
                  })
                : t("logs.inspector.tokensInOut", "{input} in · {output} out", { input: formatNumber(tokensIn), output: formatNumber(u.output_tokens) }),
          },
          {
            label: common.cost(),
            value: e.cost_known
              ? shownCost(e).money.cost(shownCost(e).amount)
              : unpriced === "yes" && Number(e.cost) > 0
                ? t("logs.inspector.costAtLeast", "At least {cost}", { cost: shownCost(e).money.cost(shownCost(e).amount) })
                : t("kaeso.usage.costUnknown", "Unknown"),
            detail:
              e.cost_basis === "none"
                ? t("logs.inspector.notBilled", "Not billed")
                : !e.cost_known
                  ? e.endpoint.endsWith("/expired")
                    ? t("logs.inspector.costUnasked", "Kaeso couldn't ask the provider how the job ended")
                    : missingPrice(unpriced, targets.searchPrice)
                  : e.cost_basis === "measured"
                    ? t("logs.inspector.costMeasured", "From the audio's length, which Kaeso read from the file")
                    : e.cost_basis === "source"
                      ? e.source === "observed"
                        ? t("logs.inspector.costFromSource", "As the source reported it; Kaeso has no price for the model")
                        : t("logs.inspector.costFromProvider", "As the provider reported it; Kaeso has no price that matches")
                      : u.estimated
                        ? t("logs.inspector.estimated", "Estimated")
                        : undefined,
          },
        ]}
      />
      {(known(e.ttfb_ms) || timing.length > 0) && (
        <Section title={t("logs.inspector.timing", "Timing")} spacing="none">
          <div className="flex flex-col gap-16">
            {known(e.ttfb_ms) && known(e.duration_ms) && <RequestTimeline ttfbMs={e.ttfb_ms} totalMs={e.duration_ms} className="w-full" />}
            {timing.length > 0 && <KeyValue items={timing} />}
          </div>
        </Section>
      )}
      <Section title={t("logs.inspector.route", "Route")} spacing="none">
        <KeyValue
          items={[
            {
              label: t("logs.inspector.format", "Format"),
              value:
                !e.egress_dialect || e.ingress_dialect === e.egress_dialect
                  ? dialectLabel(e.ingress_dialect)
                  : `${dialectLabel(e.ingress_dialect)} → ${dialectLabel(e.egress_dialect)}`,
            },
            {
              label: common.model(),
              value: e.model && (
                <Filtered label={t("logs.inspector.onlyModel", "Show only requests to this model")} onFilter={only({ model: e.model, provider: e.provider })}>
                  {targets.model ? (
                    <Link href={targets.model}>
                      <Named name={name} id={e.model} />
                    </Link>
                  ) : (
                    <Named name={name} id={e.model} />
                  )}
                </Filtered>
              ),
            },
            ...(e.chosen_model ? [{ label: t("logs.inspector.chosenModel", "Chosen by the router"), value: e.chosen_model, mono: true }] : []),
            ...(e.requested_model === e.model ? [] : [{ label: t("logs.inspector.requestedAs", "Requested as"), value: e.requested_model, mono: true }]),
            {
              label: common.provider(),
              value: e.provider && <ProviderBadge provider={e.provider} name={providers.name(e.provider)} withName size="sm" />,
            },
            ...(e.reasoning_effort ? [{ label: t("logs.param.reasoningEffort", "Reasoning effort"), value: e.reasoning_effort, mono: true }] : []),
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
                        <Opens href={targets.alias}>{e.alias}</Opens>
                      </Filtered>
                    ),
                    mono: true,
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
                    {l.label === ELSE ? t("logs.routeLabel.else", "Else") : <Id>{l.label}</Id>}
                  </Filtered>
                  <Text variant="small" tone="secondary">
                    {labelDetail(l)}
                  </Text>
                  {l.request_id && (
                    <Link href={targets.log(l.request_id)}>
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
                        <Opens href={targets.prompt}>
                          {t("logs.inspector.promptVersion", "{name} v{version}", { name: e.prompt.name, version: e.prompt.version })}
                        </Opens>
                      </Filtered>
                    ),
                    mono: true,
                  },
                ]
              : []),
            ...(e.line
              ? [
                  {
                    label: t("logs.inspector.line", "Model line"),
                    value: e.line,
                    mono: true,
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
                              <Id>{f.model}</Id>
                            </span>
                            <Text variant="small" tone="secondary">
                              {f.skipped
                                ? t("logs.inspector.skippedRecently", "Skipped; it failed moments ago")
                                : f.retried
                                  ? t("logs.inspector.failedTriedAgain", "Failed after {duration}; tried again", { duration: timeTaken(f.duration_ms) })
                                  : t("logs.inspector.failedAfter", "Failed after {duration}", { duration: timeTaken(f.duration_ms) })}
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
              value: e.upstream_request_id,
              mono: true,
              ...(e.upstream_request_id ? { copy: e.upstream_request_id } : {}),
            },
          ]}
        />
      </Section>
      <Section title={t("logs.inspector.sentBy", "Sent by")} spacing="none">
        <KeyValue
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
                  {groupNames.name(g)}
                </Filtered>
              ),
            })),
            e.source_id
              ? {
                  label: t("logs.filter.reportedBy", "Reported by"),
                  value: (
                    <Filtered label={t("logs.inspector.onlySource", "Show only requests this source reported")} onFilter={only({ source_id: e.source_id })}>
                      {targets.source ? (
                        <Link href={targets.source}>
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
                          value: e.key_id && (
                            <Filtered label={t("logs.inspector.onlyKey", "Show only requests with this key")} onFilter={only({ key: e.key_id })}>
                              <Opens href={targets.key}>{keyName(e.key_id)}</Opens>
                            </Filtered>
                          ),
                        },
            { label: t("logs.inspector.clientIp", "Client IP"), value: e.client_ip, mono: true },
            ...(e.client
              ? [
                  {
                    label: t("logs.inspector.client", "Client"),
                    value: (
                      <Filtered
                        label={t("logs.inspector.onlyClient", "Show only requests from {client}", { client: clientLabel(e.client) })}
                        onFilter={only({ client: e.client })}
                      >
                        <ClientName id={e.client} name={[clientName({ ...e, client: e.client }), e.client_version].filter(Boolean).join(" ")} />
                      </Filtered>
                    ),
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
                        {e.repository}
                      </Filtered>
                    ),
                    mono: true,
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
                        {e.branch}
                      </Filtered>
                    ),
                    mono: true,
                    copy: e.branch,
                  },
                ]
              : []),
            {
              label: t("logs.column.userAgent", "User agent"),
              value: e.user_agent && <Named name={describeUserAgent(e.user_agent)} id={e.user_agent} />,
              ...(e.user_agent ? { copy: e.user_agent } : {}),
            },
            ...(e.tags.length
              ? [
                  {
                    label: t("logs.inspector.tags", "Tags"),
                    value: (
                      <span className="-my-2 flex flex-wrap gap-4 coarse:gap-y-12">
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
            items={e.guardrails.map((g) => ({
              label: g.name,
              value: (
                <span className="flex min-w-0 flex-col">
                  <Text>
                    {t("logs.inspector.guardrailRun", "{phase}: {action} in {duration}", {
                      phase: guardrailPhaseLabel(g.phase),
                      action: guardrailActionLabel(g.action),
                      duration: timeTaken(g.duration_ms),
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
            items={[
              { label: t("logs.inspector.events", "Events"), value: formatNumber(sp.events) },
              { label: t("logs.inspector.bytesSent", "Bytes sent"), value: formatBytes(sp.bytes) },
              { label: t("logs.inspector.firstByteSent", "First byte sent"), value: known(sp.first_byte_ms) ? timeTaken(sp.first_byte_ms) : common.none() },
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
            <ShareBar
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
            {caching.length > 0 && <KeyValue items={caching} />}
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
  if (!e.content) return <NotLogged observed={e.source === "observed"} className="mt-16" />;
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
                keepMounted={false}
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
                <KeyValue items={view.params.map((p) => ({ label: p.label, value: p.value, mono: true }))} />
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
  if (!e.content) return <NotLogged observed={e.source === "observed"} className="mt-16" />;
  if (isEmbedding(e)) {
    return (
      <Empty
        size="compact"
        className="mt-16"
        title={t("logs.inspector.noVectors", "Vectors aren't kept")}
        description={t("logs.inspector.noVectorsHint", "Embedding replies are numbers only; the log keeps their usage, not the vectors.")}
      />
    );
  }
  if (reply === null || reply === undefined) {
    return (
      <Empty
        size="compact"
        className="mt-16"
        title={t("logs.inspector.noReply", "No reply")}
        description={
          e.error_kind
            ? t("logs.inspector.failedBeforeReply", "The request failed before a reply arrived.")
            : t("logs.inspector.noReplyStored", "No reply was stored for this request.")
        }
      />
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
        {view && <Badge>{e.error_kind ? t("logs.inspector.incomplete", "Incomplete") : view.stop}</Badge>}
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
