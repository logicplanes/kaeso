import { useState } from "react";
import { ScopePicker, type ScopePickerModel, type ScopePickerProvider, type ScopePickerValue } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

const providers: ScopePickerProvider[] = [
  { id: "anthropic", name: "Anthropic", connected: true },
  { id: "openai", name: "OpenAI", connected: true },
  { id: "deepseek", name: "DeepSeek", connected: true },
  { id: "google", name: "Google AI Studio" },
  { id: "elevenlabs", name: "ElevenLabs", searchOnly: true },
];

const models: ScopePickerModel[] = [
  { value: "cm_opus", provider: "anthropic", model: "claude-opus-5-6", name: "Claude Opus 5.6" },
  { value: "cm_sonnet", provider: "anthropic", model: "claude-sonnet-5-6", name: "Claude Sonnet 5.6" },
  { value: "cm_haiku", provider: "anthropic", model: "claude-haiku-5-5", name: "Claude Haiku 5.5" },
  { value: "cm_gpt", provider: "openai", model: "gpt-5.4", name: "GPT-5.4" },
  { value: "cm_mini", provider: "openai", model: "gpt-5.4-mini", name: "GPT-5.4 mini" },
  { value: "cm_flash", provider: "deepseek", model: "deepseek-flash" },
  { value: "cm_gemini", provider: "google", model: "gemini-3.1-pro", name: "Gemini 3.1 Pro" },
];

export const meta = {
  title: "ScopePicker",
  description: "What a limit counts: every request, or any mix of providers and models.",
  moved: {
    to: "model-picker",
    says: "ScopePicker is deprecated: the next minor release removes it. A ModelPicker with multiple, wholeProviders and fullWidth is the same field, with the chosen ones on it.",
  },
  entry: "kaeso",
  import: "ScopePicker",
  keyboard: [
    ["Enter", "Opens the list, and in it adds or removes the active provider or model"],
    ["A–Z", "Searches providers and models by name or id"],
    ["Up Down", "Moves through the list"],
    ["Escape", "Closes the list"],
  ],
  a11y: [
    "The pill is a button named by its label; the list is a multi-select listbox with a group for providers and one per provider for its models.",
    "Each chip's remove button names what it removes, such as “Remove Anthropic”.",
  ],
};
export const examples = [
  { id: "limit", title: "A limit's scope", fn: "Limit", minHeight: 420 },
  { id: "every", title: "Nothing chosen yet", fn: "Every", minHeight: 420 },
];
export function Limit() {
  const [value, setValue] = useState<ScopePickerValue>({ providers: ["anthropic"], models: ["cm_flash"] });
  return (
    <div className="w-400 max-w-full">
      <ScopePicker label="Counts requests to" providers={providers} models={models} value={value} onValueChange={setValue} />
    </div>
  );
}
export function Every() {
  return (
    <div className="w-400 max-w-full">
      <ScopePicker label="Counts requests to" providers={providers} models={models} />
    </div>
  );
}
export function States() {
  return (
    <>
      <StateSection title="Every provider and model">
        <div className="w-400 max-w-full">
          <ScopePicker label="Counts requests to" providers={providers} models={models} />
        </div>
      </StateSection>
      <StateSection title="Several chosen, with long names">
        <div className="w-320 max-w-full">
          <ScopePicker
            label="Counts requests to"
            providers={providers}
            models={models}
            value={{ providers: ["google", "openai"], models: ["cm_opus", "cm_sonnet", "cm_flash"] }}
          />
        </div>
      </StateSection>
      <StateSection title="Hovered, focused and turned off">
        <div className="flex w-400 max-w-full flex-col gap-24">
          <ScopePicker aria-label="Scope" providers={providers} models={models} data-force="hover" />
          <ScopePicker aria-label="Scope" providers={providers} models={models} data-force="focus" />
          <ScopePicker aria-label="Scope" providers={providers} models={models} value={{ providers: ["deepseek"], models: [] }} disabled />
        </div>
      </StateSection>
    </>
  );
}
