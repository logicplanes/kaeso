import { ShareBar } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "ShareBar",
  description: "How a whole divides: which provider gets which part of the requests, which project which part of the cost.",
  group: "Charts and numbers",
  entry: "charts",
  import: "ShareBar",
};
export const examples = [{ id: "share", title: "Requests by provider", fn: "Share" }];
export function Share() {
  return (
    <div className="w-480">
      <ShareBar
        aria-label="Requests by provider"
        slices={[
          { id: "openai", label: "OpenAI", value: 7420 },
          { id: "anthropic", label: "Anthropic", value: 5060 },
        ]}
      />
    </div>
  );
}

export function States() {
  return (
    <>
      <StateSection title="Three equal parts, without a legend">
        <div className="flex w-400 flex-col gap-24">
          <Share />
          <ShareBar
            aria-label="Requests by region"
            slices={[
              { id: "eu", label: "EU", value: 1200 },
              { id: "us", label: "US", value: 1200 },
              { id: "ap", label: "Asia Pacific", value: 1200 },
            ]}
          />
          <ShareBar
            aria-label="Requests by provider, no legend"
            legend={false}
            slices={[
              { id: "openai", label: "OpenAI", value: 7420 },
              { id: "anthropic", label: "Anthropic", value: 5060 },
            ]}
          />
        </div>
      </StateSection>
    </>
  );
}
