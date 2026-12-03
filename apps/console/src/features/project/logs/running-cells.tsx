import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Spinner, Stat, StatGroup, StatusCode, Text, VisuallyHidden } from "@logicplanes/kaeso-ui";
import { formatDate, formatDuration, formatNumber } from "@logicplanes/kaeso-ui/format";
import type { RunningPhase } from "~/api/generated/types";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { outputRate, shownOutput, type LiveRow, type Output, type RunningState } from "./running";
import { onTick } from "./ticker";

export const phaseLabel = (phase: RunningPhase): string =>
  ({
    starting: t("logs.running.starting", "Starting"),
    waiting: t("logs.running.waiting", "Waiting for the provider"),
    retrying: t("logs.running.retrying", "Trying again"),
    falling_back: t("logs.running.fallingBack", "Falling back"),
    streaming: t("logs.running.streaming", "Streaming"),
    thinking: t("logs.running.thinking", "Thinking"),
    tool_call: t("logs.running.toolCall", "Writing a tool call"),
  })[phase];

// Under a minute in tenths of a second, so the count moves; after that in whole seconds.
export const elapsedText = (ms: number): string => formatDuration(Math.max(0, ms), { precise: ms < 60_000 });

/** Text a clock writes straight into the page, so a count that moves redraws no row. */
export function Ticking({ text, tone }: { text: (now: number) => string; tone?: "secondary" | "tertiary" | undefined }) {
  const ref = useRef<HTMLSpanElement>(null);
  const read = useRef(text);
  useLayoutEffect(() => {
    read.current = text;
  });
  useLayoutEffect(
    () =>
      onTick((now) => {
        const el = ref.current;
        const next = read.current(now);
        if (el && el.textContent !== next) el.textContent = next;
      }),
    [],
  );
  return (
    <Text tabular tone={tone}>
      <span ref={ref} />
    </Text>
  );
}

export function RunningStatus({ running }: { running: RunningState }) {
  if (running.ended) return running.ended.status ? <StatusCode code={running.ended.status} /> : <Text tone="tertiary">—</Text>;
  return (
    <span className="inline-flex items-center">
      <Spinner size="xs" />
      <VisuallyHidden>{t("logs.running.running", "Running")}</VisuallyHidden>
    </span>
  );
}

export function RunningDuration({ running }: { running: RunningState }) {
  if (running.ended) return <Text tabular>{running.ended.durationMs === null ? "—" : formatDuration(running.ended.durationMs)}</Text>;
  return <Ticking text={(now) => elapsedText(now - running.since)} />;
}

const tokensText = (input: number | null, output: number | null) =>
  `≈ ${input === null ? "—" : formatNumber(input)} / ${output === null ? "—" : formatNumber(output)}`;

export function RunningTokens({ row, output }: { row: LiveRow; output: ReadonlyMap<string, Output> }) {
  const running = row.running;
  if (!running) return null;
  const counted = (now: number) => {
    const o = output.get(row.id);
    return o && (row.stream || o.to > 0) ? shownOutput(o, now, !!running.ended) : null;
  };
  return (
    <span className="inline-flex items-baseline gap-6">
      <Ticking text={(now) => tokensText(running.inputTokens, counted(now))} />
      <Ticking
        tone="tertiary"
        text={(now) => {
          const o = output.get(row.id);
          const rate = o && !running.ended ? outputRate(o, now) : null;
          return rate === null ? "" : t("logs.running.rate", "· {rate}/s", { rate: formatNumber(rate) });
        }}
      />
    </span>
  );
}

/** A request's sheet while it runs: the same tiles its log entry fills in once it ends. */
export function RunningSummary({ row, output }: { row: LiveRow; output: ReadonlyMap<string, Output> }) {
  const running = row.running;
  if (!running) return null;
  return (
    <div className="flex flex-col gap-16">
      <Text variant="small" tone="secondary">
        {running.ended
          ? t("logs.running.endedNote", "This request has ended; its details are on their way.")
          : t("logs.running.note", "{phase}. Its details appear here when it ends.", { phase: phaseLabel(running.phase) })}
      </Text>
      <StatGroup aria-label={t("logs.inspector.summary", "Summary")}>
        <Stat
          variant="tile"
          label={t("logs.column.duration", "Duration")}
          value={<RunningDuration running={running} />}
          detail={
            <time dateTime={row.started_at}>
              {t("logs.running.startedAt", "Started {time}", { time: formatDate(row.started_at, { time: true, seconds: true }) })}
            </time>
          }
        />
        <Stat
          variant="tile"
          label={t("logs.running.firstOutput", "First output")}
          value={running.firstOutputMs === null ? "—" : formatDuration(running.firstOutputMs)}
          detail={running.firstOutputMs === null ? phaseLabel(running.phase) : t("logs.inspector.fromProvider", "From the provider")}
        />
        <Stat variant="tile" label={common.tokens()} value={<RunningTokens row={row} output={output} />} detail={t("logs.inspector.estimated", "Estimated")} />
        <Stat
          variant="tile"
          label={common.cost()}
          value="—"
          detail={
            running.tries > 1 ? t("logs.running.tries", "{count} tries", { count: formatNumber(running.tries) }) : t("logs.running.costLater", "Once it ends")
          }
        />
      </StatGroup>
    </div>
  );
}

const ANNOUNCE_EVERY_MS = 10_000;

/** Says how many requests run, politely and at most every ten seconds, for people who can't watch the rows. */
export function RunningAnnouncer({ count, on }: { count: number; on: boolean }) {
  const [said, setSaid] = useState("");
  const last = useRef(0);
  const next = on ? t("logs.running.count", "{count, plural, =0 {No requests running} one {# request running} other {# requests running}}", { count }) : "";
  useEffect(() => {
    if (next === said) return;
    const wait = Math.max(0, last.current + ANNOUNCE_EVERY_MS - Date.now());
    const timer = setTimeout(() => {
      last.current = Date.now();
      setSaid(next);
    }, wait);
    return () => clearTimeout(timer);
  }, [next, said]);
  return (
    <VisuallyHidden role="status" aria-live="polite">
      {said}
    </VisuallyHidden>
  );
}
