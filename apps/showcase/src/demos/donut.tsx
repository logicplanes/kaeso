import { Donut } from "@logicplanes/kaeso-ui";
import { useFormatters } from "@logicplanes/kaeso-ui/i18n";
import { StateSection } from "~/lib/states";
import { Labelled } from "~/lib/chart-states";

const slices = [
  { id: "gpt-6.2-sol", label: "gpt-6.2-sol", value: 84.2 },
  { id: "claude-sonnet-5-6", label: "claude-sonnet-5-6", value: 61.4 },
  { id: "gpt-6-luna", label: "gpt-6-luna", value: 22.8 },
  { id: "claude-haiku-5-5", label: "claude-haiku-5-5", value: 14.1 },
  { id: "gpt-6.1-terra", label: "gpt-6.1-terra", value: 1.2 },
];
function useMoney() {
  const { formatUSD } = useFormatters();
  return (v: number) => formatUSD(v.toFixed(2));
}

export const meta = {
  title: "Donut",
  description: "Shows how a whole divides, with the total in the middle: which models the month's cost went to.",
  group: "Charts and numbers",
  entry: "charts",
  import: "Donut",
  a11y: [
    "A hidden data table carries the value and share of every part the ring shows, small ones together as Other; “View as table” shows it.",
    "The color never stands alone: the legend names each part, and pointing at one brings it out in the ring.",
  ],
  instead: [
    { when: "Little room, or a row in a card: the same shares on one line", use: "share-bar" },
    { when: "More parts than a ring can tell apart, or how they change from day to day", use: "bar-chart" },
    { when: "How much of a budget or limit is used", use: "meter" },
  ],
};
export const examples = [{ id: "donut", title: "Spend by model", fn: "DonutDemo", minHeight: 300 }];
export function DonutDemo() {
  const money = useMoney();
  return <Donut aria-label="Spend by model" slices={slices} formatValue={money} totalLabel="Total spend" />;
}

export const kinds = [
  { name: "Small", says: "in a card, beside other figures", fn: "Small" },
  { name: "Large", says: "where the ring leads the page", fn: "Large" },
  { name: "Another figure in the middle", says: "where the sum isn't what matters", fn: "OwnTotal", wide: true },
];
export const conditions = [
  { name: "Loading", fn: "Loading" },
  { name: "Nothing yet", fn: "Nothing" },
  { name: "Couldn't load", fn: "Failed" },
  { name: "One part", fn: "One" },
  { name: "Many parts", fn: "Many" },
  { name: "Too long", fn: "TooLong" },
];
const providers = [
  { id: "openai", label: "OpenAI", value: 7420 },
  { id: "anthropic", label: "Anthropic", value: 5060 },
  { id: "google", label: "Google", value: 1310 },
];
const many = [
  ...slices,
  { id: "o3", label: "o3", value: 9.6 },
  { id: "gemini-2.5-pro", label: "gemini-2.5-pro", value: 7.4 },
  { id: "deepseek-chat", label: "deepseek-chat", value: 5.2 },
  { id: "grok-4", label: "grok-4", value: 4.8 },
  { id: "mistral-large", label: "mistral-large", value: 3.9 },
];
const long = [
  { id: "claude-sonnet-5-6-20261221", label: "claude-sonnet-5-6-20261221 (checkout-worker-production)", value: 1284.5 },
  { id: "gpt-6.2-sol", label: "gpt-6.2-sol", value: 938.25 },
];
export function Small() {
  return <Donut aria-label="Requests by provider" size="sm" slices={providers} totalLabel="Requests" />;
}
export function Large() {
  return <Donut aria-label="Requests by provider" size="lg" slices={providers} totalLabel="Requests" />;
}
export function OwnTotal() {
  return <Donut aria-label="Requests by provider" slices={providers} total="3" totalLabel="Providers" />;
}
export function Loading() {
  return <Donut aria-label="Spend by model" size="sm" slices={[]} loading />;
}
export function Nothing() {
  return <Donut aria-label="Spend by model" size="sm" slices={[]} emptyText="Nothing spent in this period" />;
}
export function Failed() {
  return <Donut aria-label="Spend by model" size="sm" slices={[]} error onRetry={() => undefined} />;
}
export function One() {
  const money = useMoney();
  return <Donut aria-label="Spend by model" size="sm" slices={slices.slice(0, 1)} formatValue={money} />;
}
export function Many() {
  const money = useMoney();
  return <Donut aria-label="Spend by model" size="sm" slices={many} formatValue={money} />;
}
export function TooLong() {
  const money = useMoney();
  return <Donut aria-label="Spend by model" size="sm" slices={long} formatValue={money} />;
}

export function States() {
  const money = useMoney();
  return (
    <>
      <StateSection title="Sizes">
        <div className="flex w-640 flex-col gap-40">
          <Donut aria-label="Small" size="sm" slices={slices} formatValue={money} />
          <Donut aria-label="Medium" slices={slices} formatValue={money} />
          <Donut aria-label="Large" size="lg" slices={slices} formatValue={money} />
        </div>
      </StateSection>
      <StateSection title="Many slices, long names, a huge total, 320px">
        <div className="flex w-640 flex-col gap-40">
          <Donut aria-label="Spend by model, twelve models" slices={many} formatValue={money} />
          <Donut aria-label="Spend by model, long names" slices={long} formatValue={money} />
          <Donut
            aria-label="Spend, lifetime"
            slices={[
              { id: "a", label: "Checkout assistant", value: 1_684_220.71 },
              { id: "b", label: "Support triage", value: 537_001.5 },
            ]}
            formatValue={money}
          />
          <div className="w-320">
            <Donut aria-label="Spend by model, 320px" slices={slices} formatValue={money} />
          </div>
        </div>
      </StateSection>
      <StateSection title="One slice, empty, loading, error">
        <div className="grid w-640 grid-cols-2 gap-x-24 gap-y-40">
          <Labelled title="One slice">
            <Donut aria-label="Spend, one model" size="sm" slices={[{ id: "gpt-6.2-sol", label: "gpt-6.2-sol", value: 84.2 }]} formatValue={money} />
          </Labelled>
          <Labelled title="Nothing spent">
            <Donut aria-label="Spend, nothing" size="sm" slices={slices.map((s) => ({ ...s, value: 0 }))} formatValue={money} />
          </Labelled>
          <Labelled title="Loading">
            <Donut aria-label="Spend, loading" size="sm" slices={[]} loading />
          </Labelled>
          <Labelled title="Error">
            <Donut aria-label="Spend, failed" size="sm" slices={slices} error onRetry={() => undefined} />
          </Labelled>
        </div>
      </StateSection>
    </>
  );
}
