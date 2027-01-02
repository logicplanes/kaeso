import { SOURCE_NAMES, SourceBadge } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "SourceBadge",
  description: "The app a request came from, with its owner's mark and its name.",
  moved: {
    to: "provider-and-model",
    says: "SourceBadge is a part of Provider and model: the same mark, for the app that sent a request.",
  },
  entry: "kaeso",
  import: "SourceBadge",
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
