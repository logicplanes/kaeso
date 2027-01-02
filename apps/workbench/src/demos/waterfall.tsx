import { useState } from "react";
import { Badge, Waterfall, type WaterfallRow } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

const T0 = Date.UTC(2026, 11, 5, 17, 56, 0);
const S = 1000;

const agents: WaterfallRow[] = [
  {
    id: "main",
    label: "Main agent",
    detail: "11 requests · 451K tokens",
    start: T0,
    end: T0 + 118 * S,
    value: "$0.62",
    share: 0.57,
  },
  {
    id: "explore-a",
    label: "Explore",
    detail: "6 requests · 214K tokens · agent-7c2e",
    start: T0 + 9 * S,
    end: T0 + 41 * S,
    value: "$0.14",
    share: 0.13,
    depth: 1,
  },
  {
    id: "review",
    label: "general-purpose",
    detail: "3 requests · 96K tokens · agent-41b9",
    start: T0 + 18 * S,
    end: T0 + 33 * S,
    value: "$0.09",
    share: 0.08,
    depth: 2,
  },
  {
    id: "explore-b",
    label: "Explore",
    detail: "5 requests · 188K tokens · agent-a3f0",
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
    detail: "3 requests · 61K tokens · agent-e52d",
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

const days: WaterfallRow[] = [
  { id: "p1", label: "Prompt 1", detail: "40 requests · 1.8M tokens", start: T0, end: T0 + 3 * 3600 * S, value: "$2.90", share: 0.31 },
  {
    id: "p2",
    label: "Prompt 2",
    badges: <Badge tone="danger">4 failed</Badge>,
    detail: "4 requests · 0 tokens",
    start: T0 + 30 * 3600 * S,
    end: T0 + 30.4 * 3600 * S,
    failed: true,
    value: "$0.00",
    share: 0,
  },
  { id: "p3", label: "Prompt 3", detail: "51 requests · 2.3M tokens", start: T0 + 52 * 3600 * S, end: T0 + 57 * 3600 * S, value: "$6.41", share: 0.69 },
];

const failed: WaterfallRow[] = [
  { ...agents[0]!, id: "ok", end: T0 + 71 * S },
  { ...agents[4]!, id: "failed", badges: <Badge tone="danger">3 failed</Badge>, failed: true, value: "$0.00", share: 0 },
];

export const meta = {
  title: "Waterfall",
  description:
    "Shows when each part of one piece of work ran and how long it took, such as the agents of a coding session, each under the one that started it.",
  group: "Charts and numbers",
  entry: "waterfall",
  import: "Waterfall",
  keyboard: [
    ["Tab", "Moves from row to row, where rows open something"],
    ["Enter Space", "Chooses the row, or lets go of the chosen one"],
  ],
  a11y: [
    "A list with a name: each row reads its words, when it started and how long it took, then its share and value.",
    "A row that opens something is a button with aria-pressed; the others are plain text.",
    "The axis and the bars are hidden from screen readers, which hear the times instead.",
  ],
  instead: [
    { when: "How many there were in each hour or day", use: "bar-chart" },
    { when: "Who or what has the most, whenever it ran", use: "rank-list" },
    { when: "What leads to what, without the time it took", use: "flow-canvas" },
  ],
};
export const examples = [{ id: "agents", title: "A session by agent", fn: "Agents", minHeight: 360 }];

export function Agents() {
  const [selected, setSelected] = useState<string | undefined>();
  return (
    <div className="w-full">
      <Waterfall aria-label="The session by agent" rows={agents} selected={selected} onOpen={(id) => setSelected((s) => (s === id ? undefined : id))} />
    </div>
  );
}

export const kinds = [
  { name: "Since the start", says: "for work of seconds or minutes", fn: "Elapsed", wide: true },
  { name: "The time of day", says: "for work that goes on over hours or days", fn: "Clock", wide: true },
];
export const conditions = [
  { name: "One chosen", fn: "Chosen" },
  { name: "Little room", fn: "Narrow" },
  { name: "Work in pieces, not in one run", fn: "InPieces" },
  { name: "All of it failed", fn: "Failed" },
  { name: "Loading", fn: "Loading" },
  { name: "Empty", fn: "Nothing" },
];
export function Elapsed() {
  return (
    <div className="w-full">
      <Waterfall aria-label="The session by prompt" rows={prompts.slice(0, 2)} />
    </div>
  );
}
export function Clock() {
  return (
    <div className="w-full">
      <Waterfall aria-label="A day's session by prompt" rows={day} scale="clock" />
    </div>
  );
}
export function Chosen() {
  const [selected, setSelected] = useState<string | undefined>("p2");
  return (
    <div className="w-full">
      <Waterfall
        aria-label="The session by prompt, one chosen"
        rows={prompts.slice(0, 2)}
        selected={selected}
        onOpen={(id) => setSelected((s) => (s === id ? undefined : id))}
      />
    </div>
  );
}
export function Narrow() {
  return (
    <div className="w-320 max-w-full">
      <Waterfall aria-label="The session by agent, in little room" rows={agents.slice(0, 2)} />
    </div>
  );
}
export function InPieces() {
  return (
    <div className="w-full">
      <Waterfall aria-label="A prompt and what ran beside it" rows={[prompts[0]!, prompts[2]!]} />
    </div>
  );
}
export function Failed() {
  return (
    <div className="w-full">
      <Waterfall aria-label="The session by agent, one failed" rows={failed} />
    </div>
  );
}
export function Loading() {
  return (
    <div className="w-full">
      <Waterfall aria-label="The session by agent, loading" rows={[]} loading loadingRows={2} />
    </div>
  );
}
export function Nothing() {
  return (
    <div className="w-full">
      <Waterfall aria-label="The session by agent, empty" rows={[]} empty="No requests of this session in this range" />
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
      <StateSection title="Days, one of them failed as a whole">
        <div className="w-760">
          <Waterfall aria-label="A session of three days by prompt" rows={days} scale="clock" />
        </div>
      </StateSection>
      <StateSection title="In little room">
        <div className="w-320 max-w-full">
          <Waterfall aria-label="The session by agent, in little room, Explore chosen" rows={agents} selected="explore-a" onOpen={() => {}} />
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
