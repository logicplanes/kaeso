import { useState } from "react";
import { Input, List, ProviderPicker, StepDialog, Toolbar, icons, useStepDialog, type ProviderPickerOption } from "@logicplanes/kaeso-ui";
import { models } from "~/fixtures/kaeso";
import { FIELD_STATES, StateGrid } from "~/lib/state-grid";
import { StateSection } from "~/lib/states";

const providers: ProviderPickerOption[] = [
  { id: "openai", name: "OpenAI", connected: true, hint: "2 keys" },
  { id: "anthropic", name: "Anthropic", connected: true, hint: "1 key" },
  { id: "baseten", name: "Baseten" },
  { id: "cloudflare-ai-gateway", name: "Cloudflare AI Gateway" },
  { id: "alibaba", name: "QwenCloud" },
  { id: "cerebras", name: "Cerebras" },
  { id: "cohere", name: "Cohere" },
  { id: "deepseek", name: "DeepSeek" },
  { id: "fireworks-ai", name: "Fireworks AI" },
  { id: "gemini-agent-platform", name: "Gemini Enterprise Agent Platform" },
  { id: "google", name: "Google AI Studio" },
  { id: "groq", name: "Groq" },
  { id: "huggingface", name: "Hugging Face" },
  { id: "minimax", name: "MiniMax" },
  { id: "mistral", name: "Mistral" },
  { id: "nebius", name: "Nebius Token Factory" },
  { id: "nvidia", name: "NVIDIA" },
  { id: "moonshotai", name: "Moonshot" },
  { id: "ollama-cloud", name: "Ollama Cloud" },
  { id: "openrouter", name: "OpenRouter" },
  { id: "orcarouter", name: "OrcaRouter" },
  { id: "perplexity", name: "Perplexity" },
  { id: "typesafe", name: "TypeSafe" },
  { id: "deepinfra", name: "DeepInfra" },
  { id: "upstage", name: "Upstage" },
  { id: "ionos", name: "IONOS AI Model Hub" },
  { id: "novita-ai", name: "Novita AI" },
  { id: "volcengine", name: "Volcengine Ark" },
  { id: "ovhcloud", name: "OVHcloud AI Endpoints" },
  { id: "amazon-bedrock", name: "Amazon Bedrock" },
  { id: "qianfan", name: "Baidu Qianfan" },
  { id: "azure", name: "Azure" },
  { id: "replicate", name: "Replicate" },
  { id: "deepgram", name: "Deepgram" },
  { id: "cartesia", name: "Cartesia" },
  { id: "sambanova", name: "SambaNova" },
  { id: "scaleway", name: "Scaleway" },
  { id: "siliconflow", name: "SiliconFlow" },
  { id: "tencent-tokenhub", name: "Tencent TokenHub" },
  { id: "standardcompute", name: "Standard Compute" },
  { id: "stepfun-ai", name: "StepFun" },
  { id: "togetherai", name: "Together AI" },
  { id: "venice", name: "Venice" },
  { id: "voyage", name: "Voyage AI" },
  { id: "jina", name: "Jina AI" },
  { id: "assemblyai", name: "AssemblyAI" },
  { id: "digitalocean", name: "DigitalOcean" },
  { id: "hetzner", name: "Hetzner" },
  { id: "vercel", name: "Vercel" },
  { id: "xai", name: "SpaceX" },
  { id: "zai", name: "Z.ai" },
];

const servers: ProviderPickerOption[] = [
  { id: "vllm", name: "vLLM" },
  { id: "sglang", name: "SGLang" },
  { id: "ollama", name: "Ollama" },
  { id: "lm-studio", name: "LM Studio" },
  { id: "llama-cpp", name: "llama.cpp" },
  { id: "localai", name: "LocalAI" },
  { id: "tgi", name: "Text Generation Inference" },
  { id: "lmdeploy", name: "LMDeploy" },
  { id: "nim", name: "NVIDIA NIM" },
  { id: "docker-model-runner", name: "Docker Model Runner" },
  { id: "koboldcpp", name: "KoboldCpp" },
  { id: "tabbyapi", name: "TabbyAPI" },
  { id: "xinference", name: "Xinference" },
  { id: "mlx-lm", name: "MLX LM" },
  { id: "jan", name: "Jan" },
  { id: "other", name: "Other server or proxy", hint: "Kaeso detects the software", icon: icons.instance, fallback: true },
];

const known = ["openai", "anthropic", "amazon-bedrock", "azure", "cerebras", "deepseek", "google", "groq", "huggingface", "mistral", "openrouter", "xai"];
const some = known.flatMap((id) => providers.filter((p) => p.id === id));
const few = some.slice(0, 5);

export const meta = {
  title: "ProviderPicker",
  description: "Whose key is it, whose models are shown: one provider out of a few or out of all of them, found by its logo or its name.",
  group: "Fields",
  entry: "kaeso",
  import: "ProviderPicker",
  keyboard: [
    ["A–Z", "Searches by name, by id and by what else a provider is called, such as Claude for Anthropic"],
    ["Up Down", "Moves through providers, between tiles by rows; Down leads from the search to them, Up back to it"],
    ["Left Right", "Moves between tiles"],
    ["Enter", "Chooses the provider it is on, or the first that the search found"],
  ],
  a11y: [
    "Tiles are a radio group under a search field, with Connected and Other providers as groups; a screen reader hears how many the search found.",
    "The arrow keys only move the choice; a press or Enter also calls onChoose, so a dialog step can continue at once.",
    "In a form or a bar it is a button that opens a search over a listbox, and with nine providers or fewer a select without a search.",
  ],
  instead: [
    { when: "One of a provider's models, or whole providers beside single models", use: "model-picker" },
    { when: "A few choices that need a sentence each", use: "radio" },
    { when: "One of many of something else: members, projects, time zones", use: "combobox" },
  ],
};
export const examples = [
  { id: "key", title: "The first step of adding a key", fn: "AddKey" },
  { id: "bar", title: "In a toolbar", fn: "InABar", minHeight: 420 },
];
function Tiles({ value, onChoose }: { value: string | null; onChoose: (id: string) => void }) {
  const step = useStepDialog();
  return (
    <ProviderPicker
      appearance="grid"
      aria-label="Provider"
      providers={some}
      value={value}
      onValueChange={(id) => id && onChoose(id)}
      onChoose={(id) => {
        onChoose(id);
        step?.advance();
      }}
    />
  );
}
export function AddKey() {
  const [provider, setProvider] = useState<string | null>(null);
  const [key, setKey] = useState("");
  const name = some.find((p) => p.id === provider)?.name ?? "";
  return (
    <StepDialog
      inline
      size="md"
      title="Add provider key"
      submitLabel="Add key"
      onSubmit={() => setKey("")}
      steps={[
        {
          id: "provider",
          title: "Which provider is the key for?",
          blockedReason: provider ? undefined : "Choose a provider",
          content: <Tiles value={provider} onChoose={setProvider} />,
        },
        {
          id: "key",
          title: `Paste your ${name} API key`,
          blockedReason: key ? undefined : "Paste the API key",
          content: <Input secret label={`${name} API key`} value={key} onChange={(e) => setKey(e.target.value)} />,
        },
      ]}
    />
  );
}
export function InABar() {
  const [provider, setProvider] = useState<string | null>("anthropic");
  const rows = models.filter((m) => !provider || m.provider === provider).map((m) => ({ id: m.id, title: m.name }));
  return (
    <div className="w-full">
      <Toolbar aria-label="Models">
        <ProviderPicker
          appearance="select"
          size="sm"
          aria-label="Provider"
          allLabel="All providers"
          providers={some}
          value={provider}
          onValueChange={setProvider}
        />
      </Toolbar>
      <List aria-label="Models" items={rows} />
    </div>
  );
}
export const kinds = [
  { name: "Tiles", says: "for a step of its own, large enough to go by the logo", fn: "Servers", wide: true },
  { name: "A field", says: "of a form, with its label", fn: "One" },
  { name: "A filter", says: "whose first choice is all of them", fn: "Filter" },
  { name: "A list", says: "that is always open, in a dialog with nothing else to ask", fn: "Open", wide: true },
];
export const conditions = [
  { name: "Nothing chosen", fn: "Unset" },
  { name: "A few, without a search", fn: "Few" },
  { name: "Loading", fn: "Loading" },
  { name: "Wrong", fn: "Wrong" },
  { name: "Off, with the reason", fn: "Off" },
  { name: "Read only", fn: "ReadOnly" },
  { name: "One chosen, one that can't be", fn: "Chosen" },
];
export function Servers() {
  const [server, setServer] = useState<string | null>("ollama");
  return (
    <div className="w-560 max-w-full">
      <ProviderPicker
        appearance="grid"
        ordered
        aria-label="Server software"
        placeholder="Search server software"
        providers={servers}
        value={server}
        onValueChange={setServer}
      />
    </div>
  );
}
export function One() {
  const [provider, setProvider] = useState<string | null>("mistral");
  return (
    <div className="w-240">
      <ProviderPicker appearance="select" fullWidth label="Provider" providers={some} value={provider} onValueChange={setProvider} />
    </div>
  );
}
export function Filter() {
  const [provider, setProvider] = useState<string | null>("anthropic");
  return (
    <ProviderPicker
      appearance="select"
      size="sm"
      aria-label="Provider"
      allLabel="All providers"
      providers={some}
      value={provider}
      onValueChange={setProvider}
    />
  );
}
export function Open() {
  const [provider, setProvider] = useState<string | null>("openai");
  return (
    <div className="w-400 max-w-full">
      <ProviderPicker aria-label="Provider" providers={some} value={provider} onValueChange={setProvider} />
    </div>
  );
}
export function Unset() {
  const [provider, setProvider] = useState<string | null>(null);
  return (
    <div className="w-240">
      <ProviderPicker appearance="select" fullWidth label="Provider" providers={some} value={provider} onValueChange={setProvider} />
    </div>
  );
}
export function Few() {
  const [provider, setProvider] = useState<string | null>("openai");
  return (
    <div className="w-240">
      <ProviderPicker appearance="select" fullWidth label="Provider" providers={few} value={provider} onValueChange={setProvider} />
    </div>
  );
}
export function Loading() {
  return (
    <div className="w-240">
      <ProviderPicker appearance="select" fullWidth label="Provider" placeholder="Loading providers" providers={[]} loading />
    </div>
  );
}
export function Wrong() {
  const [provider, setProvider] = useState<string | null>(null);
  return (
    <div className="w-240">
      <ProviderPicker
        appearance="select"
        fullWidth
        label="Provider"
        providers={some}
        value={provider}
        onValueChange={setProvider}
        error={provider ? undefined : "Choose whose price it is."}
      />
    </div>
  );
}
export function Off() {
  return (
    <div className="w-240">
      <ProviderPicker appearance="select" fullWidth label="Provider" providers={some} value="openai" disabled disabledReason="Set by the key." />
    </div>
  );
}
export function ReadOnly() {
  return (
    <div className="w-240">
      <ProviderPicker appearance="select" fullWidth label="Provider" providers={some} value="openai" readOnly />
    </div>
  );
}
export function Chosen() {
  const [provider, setProvider] = useState<string | null>("groq");
  return (
    <div className="w-320 max-w-full">
      <ProviderPicker
        appearance="grid"
        aria-label="Provider"
        providers={[...some.slice(6, 9), { id: "togetherai", name: "Together AI", disabled: true, hint: "Not in your region" }]}
        value={provider}
        onValueChange={setProvider}
      />
    </div>
  );
}

export function States() {
  return (
    <>
      <StateGrid
        title="States"
        kinds={[
          { label: "filter", id: "filter" },
          { label: "field", id: "field" },
          { label: "few", id: "few" },
        ]}
        states={[
          ...FIELD_STATES.slice(0, 2),
          { label: "Pressed", id: "pressed", props: { "data-force": "pressed" } },
          ...FIELD_STATES.slice(2).filter((s) => s.id !== "invalid"),
          { label: "Loading", id: "loading", props: { loading: true } },
        ]}
        render={(k, p) => (
          <div className="w-200">
            <ProviderPicker
              appearance="select"
              aria-label="Provider"
              providers={k.id === "few" ? few : some}
              value="openai"
              {...(k.id === "filter" ? { size: "sm", allLabel: "All providers" } : { fullWidth: true })}
              {...p}
            />
          </div>
        )}
      />
      <StateSection title="Tiles: every provider; chosen, hovered, focused and unavailable">
        <div className="w-560 max-w-full">
          <ProviderPicker
            appearance="grid"
            aria-label="Provider"
            value="mistral"
            providers={providers.map((p) =>
              p.id === "deepseek"
                ? { ...p, "data-force": "hover" }
                : p.id === "groq"
                  ? { ...p, "data-force": "focus" }
                  : p.id === "togetherai"
                    ? { ...p, disabled: true, hint: "Not offered in your region" }
                    : p,
            )}
          />
        </div>
      </StateSection>
      <StateSection title="Nothing connected yet">
        <div className="w-400 max-w-full">
          <ProviderPicker aria-label="Provider" providers={providers.map((p) => ({ id: p.id, name: p.name }))} />
        </div>
      </StateSection>
      <StateSection title="Turned off, and too narrow">
        <div className="flex w-480 max-w-full flex-col gap-24">
          <ProviderPicker appearance="grid" aria-label="Provider" providers={providers.slice(0, 3)} value="openai" disabled />
          <div className="w-160">
            <ProviderPicker appearance="select" fullWidth allLabel="All providers" aria-label="Provider" providers={providers} value="gemini-agent-platform" />
          </div>
          <div className="w-160">
            <ProviderPicker appearance="select" fullWidth aria-label="Provider" providers={providers.slice(7, 13)} value="gemini-agent-platform" />
          </div>
        </div>
      </StateSection>
    </>
  );
}
