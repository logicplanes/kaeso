import { SOURCE_NAMES, SourceBadge } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "SourceBadge",
  description:
    "A source's client, such as Claude Code, Codex or LiteLLM, as a tile with its owner's mark, or the source icon where Kaeso shows none, and its name beside it.",
  group: "Small marks",
  entry: "kaeso",
  import: "SourceBadge",
  a11y: [
    "The tile is an image named after the source; beside its name it hides from assistive technology.",
    "Each mark is its owner's own file in its own colours, with the owner's version for dark where there is one; the name beside it says the same in words.",
  ],
};
export const examples = [
  { id: "kinds", title: "Kinds", fn: "Kinds" },
  { id: "sizes", title: "Sizes", fn: "Sizes" },
];

export function Kinds() {
  return (
    <div className="grid grid-cols-2 gap-12">
      {Object.keys(SOURCE_NAMES).map((kind) => (
        <SourceBadge key={kind} kind={kind} withName />
      ))}
    </div>
  );
}

export function Sizes() {
  return (
    <div className="flex items-center gap-12">
      <SourceBadge kind="opentelemetry" size="sm" />
      <SourceBadge kind="opentelemetry" />
      <SourceBadge kind="opentelemetry" size="lg" />
      <SourceBadge kind="opentelemetry" size="xl" />
    </div>
  );
}

export function States() {
  return (
    <StateSection title="Beside a source's own name">
      <div className="flex flex-col gap-8">
        <SourceBadge kind="claude_code" name="Claude Code, Ada's laptop" withName />
        <SourceBadge kind="litellm" name="LiteLLM proxy, production" withName />
        <SourceBadge kind="opentelemetry" name="Support agent" withName />
      </div>
    </StateSection>
  );
}
