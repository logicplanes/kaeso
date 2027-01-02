import { ShareBar } from "@logicplanes/kaeso-ui";
import { tokenTotals } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "ShareBar",
  description: "Shows which kinds of tokens a request or a period used. Everything else it does is Taso's ShareBar.",
  group: "Charts and numbers",
  entry: "charts",
  import: "ShareBar",
  keyboard: [["Left Right", "Moves from part to part"]],
  a11y: [
    "One picture for screen readers, whose name says every kind with its count and its share.",
    "The color never stands alone: the legend names each kind.",
    "A kind of token always has the same color, here and in every other chart.",
  ],
  instead: [
    { when: "More than about six parts, or each one leads to a page", use: "rank-list" },
    { when: "How much of a limit is used", use: "limit-meter" },
    { when: "How the parts change from day to day", use: "bar-chart" },
  ],
};
export const examples = [{ id: "tokens", title: "The kinds of tokens", fn: "Tokens", description: "Each in its own color, with short figures." }];
export function Tokens() {
  return (
    <div className="w-full max-w-640">
      <ShareBar tokens={tokenTotals} />
    </div>
  );
}

export const conditions = [
  { name: "Kinds that weren't used", fn: "Unused" },
  { name: "Loading", fn: "Loading" },
];
export function Unused() {
  return (
    <div className="w-full max-w-320">
      <ShareBar tokens={{ input: 192, cacheRead: 0, output: 121 }} />
    </div>
  );
}
export function Loading() {
  return (
    <div className="w-full max-w-320">
      <ShareBar tokens={{ input: 0, cacheRead: 0, output: 0 }} loading />
    </div>
  );
}
export function States() {
  return (
    <StateSection title="Billions, nothing at all, loading">
      <div className="flex w-560 flex-col gap-32">
        <ShareBar tokens={{ input: 103_000_000_000, cacheRead: 41_000_000_000, output: 9_800_000_000, reasoning: 4_100_000_000 }} />
        <ShareBar tokens={{ input: 0, cacheRead: 0, output: 0 }} />
        <ShareBar tokens={{ input: 0, cacheRead: 0, output: 0 }} loading />
      </div>
    </StateSection>
  );
}
