import { UsageBreakdown } from "@logicplanes/kaeso-ui";
import { tokenTotals } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "UsageBreakdown",
  description: "What a request's tokens were: read, written, answered and thought, each kind always in its color.",
  moved: {
    to: "share-bar",
    says: "UsageBreakdown is deprecated: the next minor release removes it. ShareBar takes the counts as tokens and shows the same, with each kind's share.",
  },
  entry: "kaeso",
  import: "UsageBreakdown",
};
export const examples = [{ id: "tokens", title: "UsageBreakdown", fn: "Tokens" }];
export function Tokens() {
  return <UsageBreakdown tokens={tokenTotals} className="w-560" />;
}
export function States() {
  return (
    <StateSection title="Tokens">
      <div className="flex w-560 flex-col gap-32">
        <Tokens />
      </div>
    </StateSection>
  );
}
