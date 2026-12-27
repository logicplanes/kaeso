import { useState } from "react";
import { Badge, Waterfall, type WaterfallRow } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

const T0 = Date.UTC(2026, 11, 5, 17, 56, 0);
const S = 1000;

const agents: WaterfallRow[] = [
  {
    id: "main",
    label: "Main agent",
    detail: "11 requests · 451K tokens · claude-sonnet-5-6, claude-haiku-5-5",
    start: T0,
    end: T0 + 118 * S,
    value: "$0.62",
    share: 0.57,
  },
  {
    id: "explore-a",
    label: "Explore",
    detail: "6 requests · 214K tokens · claude-haiku-5-5 · agent-7c2e",
    start: T0 + 9 * S,
    end: T0 + 41 * S,
    value: "$0.14",
    share: 0.13,
    depth: 1,
  },
  {
    id: "review",
    label: "general-purpose",
    detail: "3 requests · 96K tokens · claude-sonnet-5-6 · agent-41b9",
    start: T0 + 18 * S,
    end: T0 + 33 * S,
    value: "$0.09",
    share: 0.08,
    depth: 2,
  },
  {
    id: "explore-b",
    label: "Explore",
    detail: "5 requests · 188K tokens · claude-haiku-5-5 · agent-a3f0",
    start: T0 + 9 * S,
    end: T0 + 37 * S,
    value: "$0.12",
    share: 0.11,
    depth: 1,
  },
  {
    id: "plan",
    label: "Plan",
    badges: <Badge tone="danger">1 failed</Badge>,
    detail: "2 requests · 61K tokens · claude-opus-5-6 · agent-e52d",
    start: T0 + 52 * S,
    end: T0 + 71 * S,
    value: "$0.11",
    share: 0.1,
    depth: 1,
  },
];

const prompts: WaterfallRow[] = [
  { id: "p1", label: "Prompt 1", detail: "14 requests · 612K tokens", start: T0, end: T0 + 71 * S, value: "$0.71", share: 0.66 },
  { id: "p2", label: "Prompt 2", detail: "11 requests · 388K tokens", start: T0 + 86 * S, end: T0 + 118 * S, value: "$0.35", share: 0.32 },
  {
    id: "none",
    label: "Without a prompt",
    detail: "2 requests · 18K tokens · Title, Compaction",
    start: T0 + 2 * S,
    end: T0 + 79 * S,
    quiet: true,
    value: "$0.02",
    share: 0.02,
  },
];

const day: WaterfallRow[] = [
  { id: "p1", label: "Prompt 1", detail: "31 requests · 1.4M tokens", start: T0, end: T0 + 52 * 60 * S, value: "$1.84", share: 0.41 },
  { id: "p2", label: "Prompt 2", detail: "12 requests · 506K tokens", start: T0 + 2.5 * 3600 * S, end: T0 + 2.9 * 3600 * S, value: "$0.77", share: 0.17 },
  { id: "p3", label: "Prompt 3", detail: "40 requests · 2.1M tokens", start: T0 + 4 * 3600 * S, end: T0 + 5.2 * 3600 * S, value: "$1.89", share: 0.42 },
];

export const meta = {
  title: "Waterfall",
  description: "Spans of work on one time axis, nested under the span that started them: a session's prompts or its agents.",
  group: "Charts and numbers",
  entry: "waterfall",
  import: "Waterfall",
};
export const examples = [
  { id: "agents", title: "A session by agent", fn: "Agents", minHeight: 360 },
  { id: "prompts", title: "A session by prompt", fn: "Prompts", minHeight: 240 },
];

export function Agents() {
  const [selected, setSelected] = useState<string | undefined>();
  return (
    <div className="w-full">
      <Waterfall aria-label="The session by agent" rows={agents} selected={selected} onOpen={(id) => setSelected((s) => (s === id ? undefined : id))} />
    </div>
  );
}

export function Prompts() {
  return (
    <div className="w-full">
      <Waterfall aria-label="The session by prompt" rows={prompts} />
    </div>
  );
}

export function States() {
  return (
    <>
      <StateSection title="Rows that open, one chosen">
        <div className="w-760">
          <Waterfall aria-label="The session by agent, Explore chosen" rows={agents} selected="explore-a" onOpen={() => {}} />
        </div>
      </StateSection>
      <StateSection title="Hover, pressed and focus on the first row">
        <div className="flex w-760 flex-col gap-40">
          {(["hover", "pressed", "focus"] as const).map((force) => (
            <Waterfall key={force} aria-label={`The session by prompt, ${force}`} rows={prompts} onOpen={() => {}} data-force={force} />
          ))}
        </div>
      </StateSection>
      <StateSection title="A run of hours on the clock">
        <div className="w-760">
          <Waterfall aria-label="A day's session by prompt" rows={day} scale="clock" />
        </div>
      </StateSection>
      <StateSection title="Loading and empty">
        <div className="flex w-760 flex-col gap-40">
          <Waterfall aria-label="The session by agent, loading" rows={[]} loading />
          <Waterfall aria-label="The session by agent, empty" rows={[]} empty="No requests of this session in this range" />
        </div>
      </StateSection>
    </>
  );
}
