import { CellInset, Dashboard, DashboardCell, Readout, ShareBar, SWATCHES } from "@logicplanes/kaeso-ui";
import { useFormatters } from "@logicplanes/kaeso-ui/i18n";
import { tokenTotals } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "ShareBar",
  description: "Shows how a whole divides: which project costs which part of the month, which kinds of tokens a request used.",
  group: "Charts and numbers",
  entry: "charts",
  import: "ShareBar",
  keyboard: [["Left Right", "Moves from part to part"]],
  a11y: [
    "One picture for screen readers, whose name says every part with its value and its share.",
    "The color never stands alone: the legend names each part, and pointing at one brings it out in both.",
    "Token kinds always have the same color, here and in every other chart.",
  ],
  instead: [
    { when: "More than about six parts, or each one leads to a page", use: "rank-list" },
    { when: "How much of a budget or limit is used", use: "meter" },
    { when: "How the parts change from day to day", use: "bar-chart" },
  ],
};
export const examples = [
  { id: "cost", title: "Cost by project", fn: "Cost" },
  { id: "bare", title: "Without a legend, where the words beside it name the parts", fn: "Bare" },
];

function useMoney() {
  const { formatUSD } = useFormatters();
  return (v: number) => formatUSD(v.toFixed(2));
}
const PROJECTS = [
  { id: "research", label: "Research agent", value: 109.45, color: SWATCHES[3] },
  { id: "checkout", label: "Checkout assistant", value: 54.85, color: SWATCHES[0] },
  { id: "others", label: "Others", value: 5.16, color: "var(--k-text-tertiary)" },
];

export function Cost() {
  const money = useMoney();
  return (
    <div className="w-400 max-w-full">
      <Dashboard aria-label="Spend" surface="cards" headingLevel={2}>
        <DashboardCell title="December spend">
          <Readout value={money(169.46)} detail="On pace for $200.47" />
          <CellInset>
            <ShareBar className="mt-20" aria-label="Cost by project" slices={PROJECTS} formatValue={money} />
          </CellInset>
        </DashboardCell>
      </Dashboard>
    </div>
  );
}
export function Bare() {
  return (
    <div className="flex w-400 max-w-full flex-col gap-8">
      <p className="text-small text-fg-secondary">3 of 4 calls passed, 1 failed</p>
      <ShareBar
        aria-label="Calls"
        legend={false}
        slices={[
          { id: "passed", label: "Passed", value: 3, color: "var(--k-success)" },
          { id: "failed", label: "Failed", value: 1, color: "var(--k-danger)" },
        ]}
      />
    </div>
  );
}

export const kinds = [
  { name: "Rows", says: "where there is little room, or names are long", fn: "Rows" },
  { name: "Columns", says: "where all parts fit on one line; it chooses by itself", fn: "Columns", wide: true },
  { name: "Tokens", says: "for the kinds of tokens, each in its own color, with short figures", fn: "Tokens", wide: true },
];
export const conditions = [
  { name: "Loading", fn: "Loading" },
  { name: "Nothing yet", fn: "Nothing" },
  { name: "One part", fn: "One" },
  { name: "A very small part", fn: "Small" },
  { name: "Kinds that weren't used", fn: "Unused" },
  { name: "Too long", fn: "TooLong" },
];
const PROVIDERS = [
  { id: "openai", label: "OpenAI", value: 7420 },
  { id: "anthropic", label: "Anthropic", value: 5060 },
  { id: "google", label: "Google", value: 1310 },
];
export function Rows() {
  return (
    <div className="w-full max-w-320">
      <ShareBar aria-label="Requests by provider" slices={PROVIDERS} />
    </div>
  );
}
export function Columns() {
  return (
    <div className="w-full max-w-560">
      <ShareBar aria-label="Requests by provider" slices={PROVIDERS} />
    </div>
  );
}
export function Tokens() {
  return (
    <div className="w-full max-w-640">
      <ShareBar tokens={tokenTotals} />
    </div>
  );
}
export function Loading() {
  return (
    <div className="w-full max-w-320">
      <ShareBar aria-label="Cost by project" slices={[]} loading entries={3} />
    </div>
  );
}
export function Nothing() {
  return (
    <div className="w-full max-w-320">
      <ShareBar aria-label="Cost by project" slices={[]} />
    </div>
  );
}
export function One() {
  const money = useMoney();
  return (
    <div className="w-full max-w-320">
      <ShareBar aria-label="Cost by project" slices={PROJECTS.slice(1, 2)} formatValue={money} />
    </div>
  );
}
export function Small() {
  const money = useMoney();
  return (
    <div className="w-full max-w-320">
      <ShareBar aria-label="Cost by project" slices={[PROJECTS[0]!, { ...PROJECTS[1]!, value: 0.12 }]} formatValue={money} />
    </div>
  );
}
export function Unused() {
  return (
    <div className="w-full max-w-320">
      <ShareBar tokens={{ input: 192, cacheRead: 0, output: 121 }} />
    </div>
  );
}
export function TooLong() {
  const money = useMoney();
  return (
    <div className="w-full max-w-320">
      <ShareBar
        aria-label="Cost by project"
        slices={[{ ...PROJECTS[0]!, label: "A project whose name is much longer than any column has room for", value: 1_284_503.5 }, PROJECTS[1]!]}
        formatValue={money}
      />
    </div>
  );
}

export function States() {
  return (
    <>
      <StateSection title="Three equal parts, and many parts">
        <div className="flex w-400 flex-col gap-24">
          <ShareBar
            aria-label="Requests by region"
            slices={[
              { id: "eu", label: "EU", value: 1200 },
              { id: "us", label: "US", value: 1200 },
              { id: "ap", label: "Asia Pacific", value: 1200 },
            ]}
          />
          <ShareBar aria-label="Requests by model" slices={Array.from({ length: 8 }, (_, i) => ({ id: `m${i}`, label: `Model ${i + 1}`, value: 900 >> i }))} />
        </div>
      </StateSection>
      <StateSection title="Tokens: billions, nothing at all, loading">
        <div className="flex w-560 flex-col gap-32">
          <ShareBar tokens={{ input: 103_000_000_000, cacheRead: 41_000_000_000, output: 9_800_000_000, reasoning: 4_100_000_000 }} />
          <ShareBar tokens={{ input: 0, cacheRead: 0, output: 0 }} />
          <ShareBar tokens={{ input: 0, cacheRead: 0, output: 0 }} loading />
        </div>
      </StateSection>
    </>
  );
}
