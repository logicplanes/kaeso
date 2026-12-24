import { KeyDisplay, ProviderBadge, ModelLabel, StatusCode, RequestTimeline } from "@logicplanes/kaeso-ui";
import { keys, models, providerNames } from "~/fixtures/kaeso";
import { StateCell, StateMatrix, StateRow, StateSection } from "~/lib/states";

export const meta = {
  title: "KeyDisplay",
  description: "Kaeso's identities: a redacted key with its state, a model with its provider and capabilities, an HTTP status, a request's timing.",
  group: "Kaeso",
  entry: "kaeso",
  import: "KeyDisplay, ModelLabel, ProviderBadge, StatusCode, RequestTimeline",
  a11y: [
    "A provider's tile shows the provider icon, one of Kaeso's own drawings, or the mark of a provider who allowed it; a row about a model names the model's maker. The name is always next to the tile or in its accessible label.",
    "Capability icons have tooltips and are summarized in an accessible label.",
    "Status codes carry their phrase for screen readers.",
  ],
};
export const examples = [
  { id: "keys", title: "KeyDisplay", fn: "Keys" },
  { id: "models", title: "ModelLabel and ProviderBadge", fn: "Models" },
  { id: "status", title: "StatusCode and RequestTimeline", fn: "Status" },
];
export function Keys() {
  return (
    <div className="flex flex-col gap-12">
      {keys.slice(0, 4).map((k) => (
        <KeyDisplay key={k.id} redacted={k.redacted} state={k.state} access={k.access} />
      ))}
      <KeyDisplay redacted="sk-kso-Rt82Vn…3c1d" access="both" />
    </div>
  );
}
export function Models() {
  return (
    <div className="flex flex-col gap-12">
      {models.map((m) => (
        <ModelLabel key={m.id} provider={m.provider} providerName={providerNames[m.provider]} model={m.model} name={m.name} capabilities={m.capabilities} />
      ))}
      <div className="flex gap-12">
        <ProviderBadge provider="openai" name="OpenAI" withName />
        <ProviderBadge provider="anthropic" name="Anthropic" withName />
      </div>
    </div>
  );
}
export function Status() {
  return (
    <div className="flex flex-col gap-16">
      <div className="flex gap-16">
        <StatusCode code={200} />
        <StatusCode code={429} />
        <StatusCode code={502} showText />
      </div>
      <RequestTimeline ttfbMs={412} totalMs={1840} />
    </div>
  );
}
const BADGE_SIZES = ["sm", "md", "lg", "xl", "page"] as const;
const OTHER_NAMES: Record<string, string> = {
  "docker-model-runner": "Docker Model Runner",
  fal: "fal",
  koboldcpp: "KoboldCpp",
  ollama: "Ollama",
  xinference: "Xinference",
};
const name = (id: string) => providerNames[id] ?? OTHER_NAMES[id] ?? id;
const OWN = ["amazon-bedrock", "fal", "qianfan"].map((id) => ({ id, name: name(id) }));
const ALLOWED = ["cartesia", "docker-model-runner", "koboldcpp", "siliconflow", "standardcompute", "xinference"].map((id) => ({ id, name: name(id) }));
const ICONED = ["openai", "anthropic", "ollama"].map((id) => ({ id, name: name(id) }));

function MarkMatrix({ title, marks }: { title: string; marks: { id: string; name: string }[] }) {
  return (
    <StateMatrix title={title} columns={["sm · 16", "md · 20", "lg · 28", "xl · 40", "page"]}>
      {marks.map((p) => (
        <StateRow key={p.id} label={p.name}>
          {BADGE_SIZES.map((size) => (
            <StateCell key={size} id={`${p.id}-${size}`}>
              <ProviderBadge provider={p.id} mark={p.id} name={p.name} size={size} />
            </StateCell>
          ))}
        </StateRow>
      ))}
    </StateMatrix>
  );
}

export function States() {
  return (
    <>
      <MarkMatrix title="ProviderBadge with Kaeso's own drawings for Amazon Bedrock, fal and Baidu Qianfan, at every size" marks={OWN} />
      <MarkMatrix title="ProviderBadge with the provider icon every other provider shows, at every size" marks={ICONED} />
      <StateSection title="ProviderBadge with the providers who allowed their mark, each beside its name; Docker's needs the page size">
        <div className="flex flex-wrap items-center gap-24">
          {ALLOWED.map((p) => (
            <ProviderBadge key={p.id} provider={p.id} name={p.name} size="page" withName />
          ))}
        </div>
      </StateSection>
      <StateSection title="Keys: every state, access in one outline style">
        <div className="flex flex-col gap-12">
          {(["active", "disabled", "expired", "archived"] as const).map((state) => (
            <KeyDisplay key={state} redacted="sk-kso-AbC123…wxyz" state={state} access={state === "archived" ? "both" : "inference"} />
          ))}
          <KeyDisplay redacted="sk-kso-Pl4tf0…rm42" access="platform" />
          <div className="w-240">
            <KeyDisplay redacted="sk-kso-AbC123def456ghi789…wxyz" state="expired" access="inference" />
          </div>
        </div>
      </StateSection>
      <StateSection title="Models">
        <Models />
      </StateSection>
      <StateSection title="Status">
        <Status />
      </StateSection>
      <StateSection title="StatusCode with keyboard focus: a ring around a code whose phrase is in its tooltip; a code without a phrase takes no focus">
        <div className="flex gap-16">
          <StatusCode code={200} data-force="focus" />
          <StatusCode code={429} data-force="focus" />
          <StatusCode code={503} data-force="focus" />
          <StatusCode code={599} />
        </div>
      </StateSection>
      <StateSection title="RequestTimeline at 160px, 240px and full: each time over its label, the same height whatever the times">
        <div className="flex flex-col gap-24">
          <div className="flex flex-wrap items-start gap-24">
            <RequestTimeline ttfbMs={412} totalMs={1840} width={160} />
            <RequestTimeline ttfbMs={10054} totalMs={125532} width={160} />
            <RequestTimeline ttfbMs={412} totalMs={1840} />
          </div>
          <div className="w-full max-w-480">
            <RequestTimeline ttfbMs={1054} totalMs={15532} width="full" />
          </div>
        </div>
      </StateSection>
    </>
  );
}
