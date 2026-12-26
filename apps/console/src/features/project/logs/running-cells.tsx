import { timeTaken } from "~/format/time-taken";
import { SummaryFacts } from "~/kaeso/summary-facts";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Spinner, Status, StatusCode, Text, VisuallyHidden } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import type { RunningPhase } from "~/api/generated/types";
import { locale, t } from "~/i18n";
import { common } from "~/i18n/common";
import { outputRate, shownOutput, type LiveRow, type Output, type RunningState } from "./running";
import { onTick, stillNumbers } from "./ticker";
import { startedLabel } from "./timing";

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

// Under a minute in tenths of a second, so the count moves and keeps its figures when it ends; after that in whole seconds.
export const elapsedText = (ms: number): string => timeTaken(Math.max(0, ms));

/** Text a clock writes straight into the page, so a count that moves redraws no row; with reduced motion it shows `still` and
 * never moves. `bare` takes the type of what holds it, such as a tile's figures. */
export function Ticking({
  text,
  still,
  tone,
  bare,
}: {
  text: (now: number) => string;
  still: string;
  tone?: "secondary" | "tertiary" | undefined;
  bare?: boolean | undefined;
}) {
  const ref = useRef<HTMLSpanElement>(null);
  const read = useRef(text);
  const moving = !stillNumbers();
  const write = useRef((now: number) => {
    const el = ref.current;
    const next = read.current(now);
    if (el && el.textContent !== next) el.textContent = next;
  });
  // A row drawn again, such as one that just ended, shows its new text at once, not at the next tick.
  useLayoutEffect(() => {
    read.current = text;
    if (moving) write.current(performance.now());
  });
  useLayoutEffect(() => (moving ? onTick(ref.current as HTMLSpanElement, (now) => write.current(now)) : undefined), [moving]);
  const shown = moving ? undefined : still;
  if (bare) return <span ref={ref}>{shown}</span>;
  return (
    <Text tabular tone={tone}>
      <span ref={ref}>{shown}</span>
    </Text>
  );
}

// A row says it runs in words; dozens of rows each with a spinner would repaint the table on every frame. The open
// request's sheet, one at a time, has the spinner.
export function RunningStatus({ running, spinner }: { running: RunningState; spinner?: boolean | undefined }) {
  if (running.ended) return running.ended.status ? <StatusCode code={running.ended.status} /> : <Text tone="tertiary">—</Text>;
  if (!spinner)
    return (
      <Status tone="info" size="sm">
        {t("logs.running.running", "Running")}
      </Status>
    );
  return (
    <span className="inline-flex items-center">
      <Spinner size="xs" />
      <VisuallyHidden>{t("logs.running.running", "Running")}</VisuallyHidden>
    </span>
  );
}

export function RunningDuration({ running, bare }: { running: RunningState; bare?: boolean | undefined }) {
  const took = running.ended && (running.ended.durationMs === null ? "—" : timeTaken(running.ended.durationMs));
  if (took) return bare ? took : <Text tabular>{took}</Text>;
  return <Ticking bare={bare} still="—" text={(now) => elapsedText(now - running.since)} />;
}

// Counts are written several times a second in every running row; one formatter per language serves them all.
const counters = new Map<string, Intl.NumberFormat>();
function count(n: number): string {
  const tag = locale();
  let f = counters.get(tag);
  if (!f) counters.set(tag, (f = new Intl.NumberFormat(tag, { maximumFractionDigits: 0 })));
  return f.format(n);
}

const tokensText = (input: number | null, output: number | null) => `≈ ${input === null ? "—" : count(input)} / ${output === null ? "—" : count(output)}`;

function counts(row: LiveRow, running: RunningState, output: ReadonlyMap<string, Output>) {
  return {
    still: tokensText(running.inputTokens, null),
    text: (now: number) => {
      const o = output.get(row.id);
      return tokensText(running.inputTokens, o && (row.stream || o.to > 0) ? shownOutput(o, now, !!running.ended) : null);
    },
    rate: (now: number) => {
      const o = output.get(row.id);
      return o && !running.ended ? outputRate(o, now) : null;
    },
  };
}

export function RunningTokens({ row, output }: { row: LiveRow; output: ReadonlyMap<string, Output> }) {
  const running = row.running;
  if (!running) return null;
  const { text, still, rate } = counts(row, running, output);
  return (
    <span className="inline-flex items-baseline gap-6">
      <Ticking text={text} still={still} />
      <Ticking
        tone="tertiary"
        still=""
        text={(now) => {
          const r = rate(now);
          return r === null ? "" : t("logs.running.rate", "· {rate}/s", { rate: count(r) });
        }}
      />
    </span>
  );
}

/** A request's sheet while it runs: the same tiles its log entry fills in once it ends. */
export function RunningSummary({ row, output }: { row: LiveRow; output: ReadonlyMap<string, Output> }) {
  const running = row.running;
  if (!running) return null;
  const tokens = counts(row, running, output);
  return (
    <div className="flex flex-col gap-16">
      <Text variant="small" tone="secondary">
        {running.ended
          ? t("logs.running.endedNote", "This request has ended; its details are on their way.")
          : t("logs.running.note", "{phase}. Its details appear here when it ends.", { phase: phaseLabel(running.phase) })}
      </Text>
      <SummaryFacts
        aria-label={t("logs.inspector.summary", "Summary")}
        items={[
          {
            label: t("logs.column.duration", "Duration"),
            value: <RunningDuration running={running} bare />,
            detail: <time dateTime={row.started_at}>{startedLabel(row.started_at)}</time>,
          },
          {
            label: t("logs.running.firstOutput", "First output"),
            value: running.firstOutputMs === null ? "—" : timeTaken(running.firstOutputMs),
            detail: running.firstOutputMs === null ? phaseLabel(running.phase) : t("logs.inspector.fromProvider", "From the provider"),
          },
          {
            label: common.tokens(),
            value: <Ticking bare text={tokens.text} still={tokens.still} />,
            detail: (
              <Ticking
                bare
                still={t("logs.inspector.estimated", "Estimated")}
                text={(now) => {
                  const r = tokens.rate(now);
                  return r === null ? t("logs.inspector.estimated", "Estimated") : t("logs.running.perSecond", "{rate} a second", { rate: formatNumber(r) });
                }}
              />
            ),
          },
          {
            label: common.cost(),
            value: "—",
            detail:
              running.tries > 1
                ? t("logs.running.tries", "{count} tries", { count: formatNumber(running.tries) })
                : t("logs.running.costLater", "Once it ends"),
          },
        ]}
      />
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
