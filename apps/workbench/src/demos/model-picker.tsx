import { useState } from "react";
import { ModelPicker, type ModelPickerOption, type ModelPickerProvider, type ModelScope } from "@logicplanes/kaeso-ui/playground";
import { models, providers } from "~/fixtures/kaeso";
import { FIELD_STATES, StateGrid } from "~/lib/state-grid";
import { StateSection } from "~/lib/states";

const catalogue: ModelPickerOption[] = [
  ...models.map((m) => ({
    value: m.id,
    provider: m.provider,
    model: m.model,
    name: m.name,
    capabilities: m.capabilities,
    context: m.context,
    price: `$${Number(m.input)} / $${Number(m.output)}`,
  })),
  {
    value: "bedrock-haiku",
    provider: "amazon-bedrock",
    model: "anthropic.claude-haiku-4-5-v1:0",
    name: "Claude Haiku 5.5",
    context: 200_000,
    price: "$1.1 / $5.5",
  },
  { value: "gpt-4", provider: "openai", model: "gpt-4", name: "GPT-4", context: 8_192, price: "$30 / $60", deprecated: true },
];
const offered: ModelPickerProvider[] = [
  ...providers.map((p) => ({ ...p, connected: p.id === "openai" || p.id === "anthropic" })),
  { id: "amazon-bedrock", name: "Amazon Bedrock" },
];

export const meta = {
  title: "ModelPicker",
  description: "Which model answers, which ones a key may call, what a limit counts: one or several out of a catalogue of any size.",
  group: "Fields",
  entry: "playground",
  import: "ModelPicker",
  barrel: false,
  keyboard: [
    ["Enter Space", "Opens the list with its search focused"],
    ["A–Z", "Searches by name, id or provider"],
    ["Up Down", "Moves through models"],
    ["Enter", "Chooses the active model"],
    ["Escape", "Clears the search, then closes"],
    ["Left", "With several: moves to the last chip, where Backspace removes it"],
  ],
  a11y: [
    "A button named by the model it shows, and described as “Model” by default, opens a search field over a listbox, one group per provider.",
    "Beside the search, a Provider select narrows the list to one provider; it offers only the providers whose models match the search.",
    "With several, the field's description names every chosen model.",
    "On phones the list opens as a full-screen sheet with the search on top.",
  ],
  instead: [
    { when: "Only the provider, not one of its models", use: "provider-picker" },
    { when: "A handful of models one knows by name", use: "select" },
    { when: "One or several of something else: members, projects, time zones", use: "combobox" },
  ],
};
export const examples = [
  { id: "default", title: "Model", fn: "Model" },
  { id: "header", title: "In a column header", fn: "InAHeader" },
];
export function Model() {
  const [model, setModel] = useState("model_03");
  return (
    <div className="w-440 max-w-full">
      <ModelPicker
        label="Model"
        appearance="default"
        size="md"
        fullWidth
        options={catalogue}
        providers={offered}
        recent={["model_04", "model_02"]}
        value={model}
        onValueChange={setModel}
      />
    </div>
  );
}
export function InAHeader() {
  const [model, setModel] = useState("bedrock-haiku");
  return (
    <div className="flex h-52 w-full max-w-440 items-center hairline-b">
      <ModelPicker options={catalogue} providers={offered} value={model} onValueChange={setModel} />
    </div>
  );
}
export const kinds = [
  { name: "A field", says: "of a form, with its label", fn: "One" },
  { name: "A quiet button", says: "where the model is the heading of what stands under it", fn: "Quiet" },
  { name: "Several", says: "each a chip one can take out again", fn: "Several" },
  { name: "Whole providers", says: "beside single models, for what a limit counts", fn: "Scope", wide: true },
];
export const conditions = [
  { name: "Nothing chosen", fn: "Unset" },
  { name: "Everything", fn: "Everything" },
  { name: "Loading", fn: "Loading" },
  { name: "Wrong", fn: "Wrong" },
  { name: "Off, with the reason", fn: "Off" },
  { name: "Read only", fn: "ReadOnly" },
];
export function One() {
  return (
    <div className="w-240">
      <ModelPicker label="Model" appearance="default" size="md" fullWidth options={catalogue} providers={offered} defaultValue="model_02" />
    </div>
  );
}
export function Quiet() {
  return <ModelPicker options={catalogue} providers={offered} defaultValue="model_03" />;
}
export function Several() {
  return (
    <div className="w-240">
      <ModelPicker
        multiple
        label="Models"
        allLabel="All models"
        appearance="default"
        size="md"
        fullWidth
        options={catalogue}
        providers={offered}
        defaultValue={["model_02", "model_04"]}
      />
    </div>
  );
}
export function Scope() {
  const [scope, setScope] = useState<ModelScope>({ providers: ["anthropic"], models: ["model_02"] });
  return (
    <div className="w-400 max-w-full">
      <ModelPicker
        multiple
        wholeProviders
        label="Counts requests to"
        appearance="default"
        size="md"
        fullWidth
        options={catalogue}
        providers={offered}
        value={scope}
        onValueChange={setScope}
      />
    </div>
  );
}
export function Unset() {
  return (
    <div className="w-240">
      <ModelPicker label="Model" appearance="default" size="md" fullWidth options={catalogue} providers={offered} />
    </div>
  );
}
export function Everything() {
  return (
    <div className="w-240">
      <ModelPicker multiple label="Models" allLabel="All models" appearance="default" size="md" fullWidth options={catalogue} providers={offered} />
    </div>
  );
}
export function Loading() {
  return (
    <div className="w-240">
      <ModelPicker label="Model" placeholder="Loading models" appearance="default" size="md" fullWidth options={[]} loading />
    </div>
  );
}
export function Wrong() {
  return (
    <div className="w-240">
      <ModelPicker
        label="Fallback"
        appearance="default"
        size="md"
        fullWidth
        options={catalogue}
        providers={offered}
        defaultValue="model_02"
        error="Choose another model than the first."
      />
    </div>
  );
}
export function Off() {
  return (
    <div className="w-240">
      <ModelPicker
        label="Model"
        appearance="default"
        size="md"
        fullWidth
        options={catalogue}
        providers={offered}
        defaultValue="model_03"
        disabled
        disabledReason="Set by the prompt."
      />
    </div>
  );
}
export function ReadOnly() {
  return (
    <div className="w-240">
      <ModelPicker label="Model" appearance="default" size="md" fullWidth options={catalogue} providers={offered} defaultValue="model_03" readOnly />
    </div>
  );
}

export function States() {
  return (
    <>
      <StateGrid
        title="States"
        kinds={[
          { label: "quiet", id: "quiet" },
          { label: "field", id: "field" },
          { label: "several", id: "several" },
        ]}
        states={[
          FIELD_STATES[0]!,
          FIELD_STATES[1]!,
          { label: "Pressed", id: "pressed", props: { "data-force": "pressed" } },
          ...FIELD_STATES.slice(2),
          { label: "Loading", id: "loading", props: { loading: true } },
        ]}
        render={(k, p) => (
          <div className="w-200">
            {k.id === "several" ? (
              <ModelPicker
                multiple
                aria-label="Models"
                appearance="default"
                size="md"
                fullWidth
                options={catalogue}
                providers={offered}
                defaultValue={["model_02"]}
                {...p}
              />
            ) : (
              <ModelPicker
                appearance={k.id === "quiet" ? "ghost" : "default"}
                size={k.id === "quiet" ? "sm" : "md"}
                options={catalogue}
                providers={offered}
                defaultValue="model_02"
                {...p}
              />
            )}
          </div>
        )}
      />
      <StateSection title="Sizes and long values">
        <div className="flex w-280 flex-col gap-12">
          <ModelPicker aria-label="Fallback" appearance="default" fullWidth options={catalogue} providers={offered} defaultValue="bedrock-haiku" />
          <ModelPicker aria-label="Fallback" appearance="default" size="md" fullWidth options={catalogue} providers={offered} defaultValue="bedrock-haiku" />
          <ModelPicker multiple aria-label="Models" appearance="default" options={catalogue} providers={offered} defaultValue={["model_03", "model_02"]} />
          <ModelPicker
            multiple
            aria-label="Models"
            appearance="default"
            fullWidth
            options={catalogue}
            providers={offered}
            defaultValue={["model_01", "model_02", "model_03", "bedrock-haiku", "gone-from-the-catalogue-2026-08-01"]}
          />
          <ModelPicker
            multiple
            aria-label="Models"
            appearance="default"
            size="md"
            fullWidth
            options={catalogue}
            providers={offered}
            defaultValue={catalogue.map((m) => m.value).concat("a", "b", "c", "d", "e", "f")}
          />
          <ModelPicker
            multiple
            aria-label="Models"
            appearance="default"
            size="md"
            fullWidth
            disabled
            options={catalogue}
            providers={offered}
            defaultValue={["model_01", "model_02"]}
          />
        </div>
      </StateSection>
    </>
  );
}
