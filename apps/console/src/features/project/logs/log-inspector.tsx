import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AlertDialog, Badge, Button, DialogScope, Sheet, Skeleton, StatusCode, icons } from "@logicplanes/kaeso-ui";
import type { LogEntryView } from "~/api/generated/types";
import { logEntryQuery, type LogFilters } from "~/api/queries/logs";
import { catalogueQuery } from "~/api/queries/models";
import { playgroundModelsQuery } from "~/api/queries/playground";
import { projectQuery } from "~/api/queries/projects";
import { useProjectRights } from "~/auth/rights";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { t } from "~/i18n";
import type { SearchPatch } from "~/search";
import { onPress } from "~/shell/on-press";
import { useRememberRecent } from "~/shell/recent";
import { toast } from "~/shell/toast";
import { usePhone } from "~/shell/use-phone";
import { readDraft, writeDraft } from "../playground/draft";
import { playgroundStart } from "./playground-start";
import type { LiveRow, Output } from "./running";
import { RunningStatus, RunningSummary } from "./running-cells";
import { SessionStop } from "./session-stop";

export const LogBody = onPress(
  () => import("./log-body"),
  (m) => m.LogBody,
  () => <Skeleton announce shape="fields" lines={6} />,
);
const FromLogsDialog = onPress(
  () => import("../datasets/from-logs-dialog"),
  (m) => m.FromLogsDialog,
);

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
    | "client"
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
  // Here and not with the details, whose code can come after the inspector is closed again: opening it counts.
  const projectName = useQuery({ ...projectQuery(org, project), enabled: !!logId }).data?.name;
  const time = e && formatDate(e.started_at, { time: true, seconds: true });
  useRememberRecent(
    logId && e
      ? {
          kind: "request",
          id: logId,
          label: e.model ? `${e.status} ${e.endpoint} · ${e.model}` : `${e.status} ${e.endpoint}`,
          href: `/orgs/${org}/projects/${project}/logs?log=${logId}`,
          detail: projectName && time ? t("logs.recentDetail", "{project}, {time}", { project: projectName, time }) : time,
        }
      : null,
  );
  // The header is drawn from the list's row while the request loads, so it's final from the first frame: on a phone the
  // subtitle wraps beside the actions, and a different subtitle or set of actions would push the body down.
  const head = e ?? (summary?.id === logId ? summary : undefined);
  const headName = head?.model && modelName(head.provider, head.model);
  const playground = rights.has("logs.content.view") && rights.has("playground.use");
  const toDataset = rights.has("datasets.logs.add");
  const readsContent = rights.has("logs.content.view");
  // A running request of a session can stop its session from here; the session view does it for one that ended. A stop
  // reaches only what apps send through the model API, so a Playground request can't stop a session.
  const stoppable = running && summary?.source === "api" && rights.has("sessions.stop") ? summary.client_session?.id : undefined;
  const [copying, setCopying] = useState(false);
  const phone = usePhone();
  return (
    <>
      <Sheet
        open={!!logId}
        onOpenChange={(o) => !o && onClose()}
        modal={false}
        size="lg"
        title={
          head ? (
            <span className="flex min-w-0 items-center gap-8 max-sm:items-baseline">
              {running ? <RunningStatus running={running} spinner /> : <StatusCode code={head.status} className="shrink-0" />}
              <span className={`max-sm:min-w-0 sm:truncate ${headName && headName === head.model ? "mono" : ""}`}>{headName || head.endpoint}</span>
            </span>
          ) : (
            t("logs.inspector.title", "Request")
          )
        }
        subtitle={[...(head?.model ? [head.endpoint] : []), ...(phone && head?.stream ? [t("logs.inspector.streamed", "Streamed")] : []), logId].join(" · ")}
        actions={
          stoppable || (head?.stream && !phone) || playground || toDataset ? (
            <span className="flex items-center gap-8">
              {head?.stream && !phone && <Badge>{t("logs.inspector.streamed", "Streamed")}</Badge>}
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
            <LogBody key={logId} org={org} project={project} logId={logId} keyName={keyName} onClose={onClose} onFilter={onFilter} />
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

export function useModelName(org: string, project: string) {
  const catalogue = useQuery(catalogueQuery(org, project));
  return (provider: string, model: string) => catalogue.data?.find((m) => m.provider === provider && m.model_id === model)?.effective.display_name || model;
}
