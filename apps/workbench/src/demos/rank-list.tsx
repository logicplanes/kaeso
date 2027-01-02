import { useState } from "react";
import { Avatar, Button, Dashboard, DashboardCell, ModelLabel, RankList, Sparkline, StatusCode, SWATCHES, Text } from "@logicplanes/kaeso-ui";
import { forceIn, StateSection } from "~/lib/states";

export const meta = {
  title: "RankList",
  description: "Shows who or what used the most, largest first, and leads to what each row counts.",
  group: "Charts and numbers",
  entry: "dashboard",
  import: "RankList",
  a11y: [
    "An ordered list: screen readers say how many rows there are and which one they are on.",
    "The bars are hidden from screen readers, because the figure beside each says the same.",
    "A row that leads to a page is a link, one that changes something in place is a button, and any other is plain text.",
  ],
  instead: [
    { when: "Many rows to sort, filter or compare by column", use: "data-table" },
    { when: "The parts of a whole on one line", use: "share-bar" },
    { when: "The same few things compared over time", use: "bar-chart" },
    { when: "How much of a budget or limit is used", use: "meter" },
  ],
};
export const examples = [
  { id: "models", title: "Models by requests", fn: "Models" },
  { id: "filter", title: "Choosing a row to filter by it", fn: "Filtering" },
];

const model = (provider: string, providerName: string, id: string, name?: string) => (
  <ModelLabel className="min-w-0" provider={provider} providerName={providerName} model={id} {...(name ? { name } : {})} />
);
const MODELS = [
  { id: "haiku", label: model("anthropic", "Anthropic", "claude-haiku-5-5", "Claude Haiku 5.5"), value: "31,425", secondary: "53%", share: 53, by: 0.2 },
  { id: "embed", label: model("openai", "OpenAI", "text-embedding-3-small"), value: "13,101", secondary: "22%", share: 22, by: 0.12 },
  { id: "sonnet", label: model("anthropic", "Anthropic", "claude-sonnet-5-6", "Claude Sonnet 5.6"), value: "7,911", secondary: "13%", share: 13, by: -0.17 },
  { id: "mini", label: model("openai", "OpenAI", "gpt-5.4-mini", "GPT-5.4 mini"), value: "4,672", secondary: "8%", share: 8, by: 0.13 },
  { id: "sol", label: model("openai", "OpenAI", "gpt-6.2-sol", "GPT-6.2 Sol"), value: "2,061", secondary: "4%", share: 4 },
].map(({ by, ...row }) => ({ ...row, href: `#${row.id}`, change: by === undefined ? "New" : { value: by, better: "none" as const } }));

export function Models() {
  return (
    <div className="w-full max-w-560">
      <Dashboard aria-label="Top usage" surface="cards" headingLevel={2}>
        <DashboardCell
          title="Models by requests"
          actions={
            <Button size="sm" variant="quiet" href="#models">
              All 7
            </Button>
          }
        >
          <RankList aria-label="Models by requests" items={MODELS} />
        </DashboardCell>
      </Dashboard>
    </div>
  );
}
export function Filtering() {
  const [kind, setKind] = useState("Provider overloaded");
  const failures = [
    { id: "Client disconnected", value: "201", share: 201 },
    { id: "Provider overloaded", value: "124", share: 124 },
    { id: "Rate limited", value: "120", share: 120 },
  ];
  return (
    <div className="flex w-full max-w-480 flex-col gap-12">
      <RankList aria-label="Failures by kind" items={failures.map((f) => ({ ...f, label: f.id }))} onOpen={setKind} />
      <Text variant="small" tone="secondary" className="px-12 foot:px-0">
        Shown in the request log: {kind}
      </Text>
    </div>
  );
}

export const kinds = [
  { name: "Shares", says: "for what adds up, such as requests or cost", fn: "Shares" },
  { name: "Plain rows", says: "for the latest of something", fn: "Plain" },
  { name: "Shares with their course", says: "where there is room for how each one went", fn: "Course", wide: true },
];
export const conditions = [
  { name: "Loading", fn: "Loading" },
  { name: "Nothing in the period", fn: "Nothing" },
  { name: "Couldn't load", fn: "Failed" },
  { name: "Little room", fn: "LittleRoom" },
  { name: "Too long", fn: "TooLong" },
  { name: "A row that leads nowhere", fn: "Nowhere" },
];
export function Shares() {
  return (
    <div className="w-full max-w-400">
      <RankList
        aria-label="Keys by requests"
        items={[
          { id: "web", label: "checkout-web", value: "40,334", secondary: "68%", share: 68, href: "#web" },
          { id: "worker", label: "checkout-worker", value: "17,731", secondary: "30%", share: 30, href: "#worker" },
          { id: "smoke", label: "ci-smoke-tests", value: "1,032", secondary: "2%", share: 2, href: "#smoke" },
        ]}
      />
    </div>
  );
}
export function Plain() {
  return (
    <div className="w-full max-w-400">
      <RankList
        aria-label="Latest requests"
        items={[
          { id: "1", code: 200, name: "Claude Haiku 5.5", at: "2 min ago", took: "1.4 s" },
          { id: "2", code: 529, name: "Claude Sonnet 5.6", at: "3 min ago", took: "0.2 s" },
          { id: "3", code: 200, name: "GPT-5.4 mini", at: "5 min ago", took: "3.1 s" },
        ].map(({ id, code, name, at, took }) => ({
          id,
          href: `#${id}`,
          label: (
            <>
              <StatusCode code={code} />
              <span className="min-w-0 truncate">{name}</span>
            </>
          ),
          secondary: at,
          value: took,
        }))}
      />
    </div>
  );
}
const PROJECTS = [
  { id: "checkout", name: "Checkout assistant", value: "25,621", part: "59%", share: 59, days: [18, 19, 18, 21, 20, 19, 22, 21, 19, 20] },
  { id: "search", name: "Search ranking", value: "12,443", part: "29%", share: 29, days: [9, 9, 8, 9, 14, 9, 9, 8, 9, 9] },
  { id: "triage", name: "Support triage", value: "3,484", part: "8%", share: 8, days: [3, 3, 2, 1, 1, 3, 3, 3, 2, 2] },
  { id: "tools", name: "Internal tools", value: "225", part: "1%", share: 1, days: [2, 2, 2, 0, 0, 2, 2, 2, 2, 1] },
];
export function Course() {
  return (
    <div className="w-full max-w-640">
      <RankList
        aria-label="Projects by requests"
        items={PROJECTS.map(({ id, name, value, part, share, days }, i) => ({
          id,
          href: `#${id}`,
          label: (
            <>
              <Avatar name={name} kind="org" color={SWATCHES[i]} size={20} decorative />
              <span className="min-w-0 truncate">{name}</span>
            </>
          ),
          secondary: (
            <span className="flex items-center gap-16">
              <span className="w-96 max-sm:hidden">
                <Sparkline fluid fromZero values={days} aria-label={`${name}: requests per day`} />
              </span>
              <span className="min-w-32">{part}</span>
            </span>
          ),
          value,
          share,
        }))}
      />
    </div>
  );
}
export function Loading() {
  return (
    <div className="w-full max-w-400">
      <RankList aria-label="Models by requests" items={[]} loading rows={3} />
    </div>
  );
}
export function Nothing() {
  return (
    <div className="w-full max-w-400">
      <RankList aria-label="Models by requests" items={[]} rows={3} empty="Nothing in this period" />
    </div>
  );
}
export function Failed() {
  return (
    <div className="w-full max-w-400">
      <RankList aria-label="Models by requests" items={[]} rows={3} error="Couldn't load the models" onRetry={() => {}} />
    </div>
  );
}
export function LittleRoom() {
  return (
    <div className="w-280 max-w-full">
      <RankList aria-label="Models by requests" items={MODELS.slice(0, 3)} />
    </div>
  );
}
export function TooLong() {
  return (
    <div className="w-full max-w-400">
      <RankList
        aria-label="Keys by requests"
        items={[
          { id: "long", label: "checkout-worker-for-the-nightly-batch-in-europe-and-asia", value: "1,284,503", secondary: "99%", share: 99 },
          { id: "short", label: "checkout-web", value: "12", secondary: "<1%", share: 0.01 },
        ]}
      />
    </div>
  );
}
export function Nowhere() {
  return (
    <div className="w-full max-w-400">
      <RankList
        aria-label="Clients by requests"
        items={[
          { id: "claude-code", label: "Claude Code", value: "8,214", secondary: "71%", share: 71, href: "#claude-code" },
          { id: "codex", label: "Codex", value: "2,430", secondary: "21%", share: 21, href: "#codex" },
          { id: "rest", label: "12 more clients", value: "925", secondary: "8%", share: 8 },
        ]}
      />
    </div>
  );
}
export function States() {
  return (
    <StateSection title="At rest, under the pointer, on the keyboard's focus and pressed">
      <div className="flex w-480 flex-col gap-24">
        {["", "hover", "focus", "pressed"].map((force) => (
          <div key={force} ref={force ? forceIn("a", force) : undefined}>
            <RankList aria-label={`Models ${force}`} items={MODELS.slice(0, 3)} />
          </div>
        ))}
      </div>
    </StateSection>
  );
}
