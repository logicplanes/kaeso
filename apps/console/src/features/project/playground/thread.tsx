import { memo } from "react";
import { Button, icons } from "@logicplanes/kaeso-ui";
import type { PlaygroundModel } from "~/api/queries/playground";
import {
  DecisionResponse,
  MediaResponse,
  ResponseMetrics,
  ResponseView,
  Thread as Turns,
  UserMessage,
  type DecisionImage,
  type DecisionStatus,
  type MediaKind,
  type MediaStatus,
} from "@logicplanes/kaeso-ui/playground";
import { metricsOf } from "./metrics";
import { t } from "~/i18n";
import { shown } from "./attachments";
import { errorOf, isLive, replyView, type Mode, type ResponseState, type Turn } from "./responses";

const KIND: Partial<Record<Mode, MediaKind>> = { image: "image", speech: "audio", sound_effects: "audio", music: "audio", video: "video" };

function mediaStatus(r: ResponseState): MediaStatus {
  switch (r.status) {
    case "waiting":
      return "pending";
    case "streaming":
      return "running";
    case "failed":
      return "error";
    case "stopped":
      return "stopped";
    default:
      return "done";
  }
}

function decisionStatus(r: ResponseState): DecisionStatus {
  switch (r.status) {
    case "waiting":
    case "streaming":
      return "pending";
    case "failed":
    case "stopped":
      return "error";
    default:
      return "done";
  }
}

const imageOf = (turn: Turn): DecisionImage | undefined => {
  const file = turn.files?.find((f) => f.type.startsWith("image/"));
  return file ? { src: file.data, alt: file.name } : undefined;
};

// A turn that finished keeps its object while the newest one streams, so only the newest renders
// again on each frame of a reply.
const TurnView = memo(function TurnView({
  turn,
  model,
  label,
  threadKey,
  expected,
  onRetry,
  onCancel,
  onEdit,
  busy,
  logHref,
  keysHref,
  formatCost,
}: {
  turn: Turn;
  model: PlaygroundModel | null;
  label: string;
  threadKey: string;
  expected: number;
  onRetry: ((thread: string) => void) | null;
  onCancel: ((turn: string) => void) | null;
  onEdit: (() => void) | null;
  busy: boolean;
  logHref: ((id: string) => string) | null;
  keysHref: string | null;
  formatCost: ((usd: string) => string) | undefined;
}) {
  const r = turn.response;
  const mode = turn.mode ?? "text";
  const kind = KIND[mode];
  // A reply reaches the log once it ended, so the link waits for that.
  const log = logHref && r.requestId && !isLive(r) ? logHref(r.requestId) : null;
  const keys = r.keyRefused ? keysHref : null;
  const numbers = r.status === "failed" && !r.usage ? null : { ...metricsOf(r, model, mode), formatCost };
  const actions =
    log || keys ? (
      <>
        {log && <Button size="sm" variant="quiet" icon={icons.requestLog} aria-label={t("playground.viewInLog", "View in request log")} href={log} />}
        {keys && (
          <Button size="sm" variant="quiet" href={keys}>
            {t("playground.openKeys", "Open provider keys")}
          </Button>
        )}
      </>
    ) : null;
  const name = t("playground.response", "{model} response", { model: label });
  const error = errorOf(r, !!logHref);
  return (
    <div className="flex min-w-0 flex-col gap-12">
      <UserMessage
        attachments={shown(turn.files)}
        {...(onEdit
          ? {
              actions: (
                // Out of sight while a reply comes: its row stands from the beginning, so the reply doesn't move down as it ends.
                <Button size="sm" variant="quiet" leadingIcon={icons.edit} onClick={onEdit} {...(busy ? { style: { visibility: "hidden" } } : {})}>
                  {t("playground.edit", "Edit")}
                </Button>
              ),
            }
          : {})}
      >
        {turn.prompt}
      </UserMessage>
      {mode === "decision" ? (
        <DecisionResponse
          aria-label={name}
          questions={turn.questions ?? []}
          answers={r.answers}
          status={decisionStatus(r)}
          image={imageOf(turn)}
          {...(r.status === "stopped" ? { error: t("playground.decisions.stopped", "Stopped before the model answered.") } : error ? { error } : {})}
          {...(onRetry ? { onRetry: () => onRetry(threadKey) } : {})}
          {...(numbers ? { footer: <ResponseMetrics {...numbers} /> } : {})}
          actions={actions}
        />
      ) : kind ? (
        <MediaResponse
          aria-label={name}
          kind={kind}
          status={mediaStatus(r)}
          items={r.media ?? []}
          expected={expected}
          progress={r.progress}
          {...(error ? { error } : {})}
          {...(onCancel && kind === "video" ? { onCancel: () => onCancel(turn.id) } : {})}
          {...(onRetry ? { onRetry: () => onRetry(threadKey) } : {})}
          {...(numbers ? { footer: <ResponseMetrics {...numbers} /> } : {})}
          actions={actions}
        />
      ) : (
        <ResponseView
          aria-label={name}
          {...replyView(r, !!logHref)}
          {...(onRetry ? { onRetry: () => onRetry(threadKey) } : {})}
          {...(numbers ? { metrics: numbers } : {})}
          actions={actions}
        />
      )}
    </div>
  );
});

export default function Thread({
  turns,
  model,
  label,
  threadKey,
  expected = 1,
  onRetry,
  onCancel = null,
  onEdit = null,
  busy = false,
  logHref = null,
  keysHref = null,
  formatCost,
  className,
}: {
  turns: Turn[];
  model: PlaygroundModel | null;
  label: string;
  threadKey: string;
  expected?: number | undefined;
  onRetry: ((thread: string) => void) | null;
  onCancel?: ((turn: string) => void) | null | undefined;
  /** Takes the last prompt back into the composer, from every column. */
  onEdit?: (() => void) | null | undefined;
  /** A reply is on its way in some column: Edit waits until none is. */
  busy?: boolean | undefined;
  /** Where a reply's entry in the request log opens, for someone who may read the log. */
  logHref?: ((id: string) => string) | null | undefined;
  /** Where a refused provider key is replaced, for someone who may. */
  keysHref?: string | null | undefined;
  /** Writes a reply's cost, given in dollars, such as in the organization's currency. */
  formatCost?: ((usd: string) => string) | undefined;
  className?: string | undefined;
}) {
  const last = turns.at(-1);
  return (
    <Turns className={className}>
      {/* By place, not by id: a retry takes the last turn's place, and the focus stays in it. */}
      {turns.map((turn, i) => (
        <TurnView
          key={i}
          turn={turn}
          model={model}
          label={label}
          threadKey={threadKey}
          expected={expected}
          onRetry={turn === last ? onRetry : null}
          onCancel={turn === last ? onCancel : null}
          onEdit={turn === last ? onEdit : null}
          busy={turn === last && busy}
          logHref={logHref}
          keysHref={keysHref}
          formatCost={formatCost}
        />
      ))}
    </Turns>
  );
}
