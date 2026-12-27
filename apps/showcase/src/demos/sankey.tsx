import { Sankey } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";
import { AsTable, Labelled } from "~/lib/chart-states";

const nodes = [
  { id: "checkout-web", label: "checkout-web" },
  { id: "checkout-worker", label: "checkout-worker" },
  { id: "ci-runner", label: "ci-runner" },
  { id: "gpt-6.2-sol", label: "gpt-6.2-sol" },
  { id: "claude-sonnet-5-6", label: "claude-sonnet-5-6" },
  { id: "gpt-6-luna", label: "gpt-6-luna" },
  { id: "openai", label: "OpenAI" },
  { id: "anthropic", label: "Anthropic" },
];
const links = [
  { source: "checkout-web", target: "gpt-6.2-sol", value: 4200 },
  { source: "checkout-web", target: "claude-sonnet-5-6", value: 2100 },
  { source: "checkout-worker", target: "gpt-6-luna", value: 3600 },
  { source: "checkout-worker", target: "claude-sonnet-5-6", value: 900 },
  { source: "ci-runner", target: "gpt-6-luna", value: 700 },
  { source: "gpt-6.2-sol", target: "openai", value: 4200 },
  { source: "gpt-6-luna", target: "openai", value: 4300 },
  { source: "claude-sonnet-5-6", target: "anthropic", value: 3000 },
];

export const meta = {
  title: "Sankey",
  description: "Shows what goes where: which key's requests reach which model, and which provider answers them.",
  group: "Charts and numbers",
  entry: "charts",
  import: "Sankey",
  keyboard: [
    ["Tab", "Moves to the diagram and brings out the first name's paths"],
    ["← →", "Moves from name to name and brings out its paths"],
    ["Home End", "Jumps to the first or last name"],
    ["Escape", "Shows all paths again"],
  ],
  a11y: [
    "A hidden data table carries every flow with its value; “View as table” shows it.",
    "The diagram is one tab stop, and the name the arrow keys reach is announced politely with its value.",
  ],
  instead: [
    { when: "Only how the requests divide among providers", use: "share-bar" },
    { when: "A route with its conditions and fallbacks", use: "flow-canvas" },
    { when: "What one request did, step by step", use: "waterfall" },
  ],
};
export const examples = [{ id: "routes", title: "Routes", fn: "Routes", minHeight: 380 }];
export function Routes() {
  return (
    <div className="w-full">
      <Sankey aria-label="Requests from keys to models to providers" nodes={nodes} links={links} />
    </div>
  );
}

export const kinds = [
  { name: "Two sides", says: "for what uses what", fn: "TwoSides", wide: true },
  { name: "In several steps", says: "for a way with something in between", fn: "Steps", wide: true },
];
export const conditions = [
  { name: "Loading", fn: "Loading" },
  { name: "Nothing in the period", fn: "Nothing" },
  { name: "Couldn't load", fn: "Failed" },
  { name: "Little room", fn: "LittleRoom", wide: true },
];
export function TwoSides() {
  return (
    <div className="w-full">
      <Sankey aria-label="Requests from keys to models" nodes={nodes} links={links.slice(0, 5)} height={220} />
    </div>
  );
}
export function Steps() {
  return (
    <div className="w-full">
      <Sankey aria-label="Requests from keys to models to providers" nodes={nodes} links={links} height={260} />
    </div>
  );
}
export function Loading() {
  return <Sankey aria-label="Requests from keys to models" nodes={[]} links={[]} height={200} loading />;
}
export function Nothing() {
  return <Sankey aria-label="Requests from keys to models" nodes={nodes} links={[]} height={200} emptyText="No requests in this period" />;
}
export function Failed() {
  return <Sankey aria-label="Requests from keys to models" nodes={nodes} links={links} height={200} error onRetry={() => undefined} />;
}
export function LittleRoom() {
  return (
    <div className="w-280">
      <Sankey aria-label="Requests from keys to models to providers" nodes={nodes} links={links} height={280} />
    </div>
  );
}
export function States() {
  return (
    <>
      <StateSection title="Routes">
        <div className="w-640">
          <Routes />
        </div>
      </StateSection>
      <StateSection title="Narrow: values drop, then names shorten with the full name on hover">
        <div className="flex flex-col gap-40">
          <div className="w-400">
            <Sankey aria-label="Requests from keys to models to providers, 400px" nodes={nodes} links={links} height={280} />
          </div>
          <div className="w-280">
            <Sankey aria-label="Requests from keys to models to providers, 280px" nodes={nodes} links={links} height={280} />
          </div>
        </div>
      </StateSection>
      <StateSection title="Empty, loading, error">
        <div className="grid w-640 grid-cols-2 gap-x-24 gap-y-40">
          <Labelled title="No requests">
            <Sankey aria-label="Requests, none" nodes={nodes} links={[]} height={200} />
          </Labelled>
          <Labelled title="Loading">
            <Sankey aria-label="Requests, loading" nodes={[]} links={[]} height={200} loading />
          </Labelled>
          <Labelled title="Error">
            <Sankey aria-label="Requests, failed" nodes={nodes} links={links} height={200} error onRetry={() => undefined} />
          </Labelled>
          <Labelled title="As a table">
            <AsTable>
              <Sankey aria-label="Requests, as a table" nodes={nodes} links={links} height={200} />
            </AsTable>
          </Labelled>
        </div>
      </StateSection>
    </>
  );
}
