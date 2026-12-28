import { useState } from "react";
import {
  Button,
  Checkbox,
  CheckboxGroup,
  DialogScope,
  Input,
  KeyValue,
  List,
  ModelLabel,
  Radio,
  RadioGroup,
  SecretReveal,
  Segmented,
  Select,
  StepDialog,
  icons,
  toast,
  type DialogStep,
} from "@logicplanes/kaeso-ui";
import { SECRET, models, providerNames } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "StepDialog",
  description: "A longer task, one question at a time: add a guardrail, connect a server, or choose from a list and check what was chosen.",
  group: "Layers",
  entry: "dialog",
  import: "StepDialog",
  keyboard: [
    ["Enter", "Continues from a single-line field"],
    ["mod Enter", "Continues from anywhere in the step"],
    ["Escape", "Closes from any step and returns focus to the trigger"],
    ["Tab", "Moves within the step shown"],
  ],
  a11y: [
    "Continue puts the focus on the new step's first field, or on its main button when it has none; on the safe one when the main one destroys.",
    "Back returns to the control one had last in that step, such as a row or a chosen provider, scrolled as it was.",
    "Each step is a region named by its question, and a screen reader hears its number and its question.",
    "When Enter can't go on yet, the reason stands beside the buttons and is announced.",
    "A step that was left keeps what was entered; the focus never reaches it while another one shows.",
  ],
  instead: [
    { when: "A few fields that fit one view", use: "dialog" },
    { when: "A question before something is lost for good", use: "alert-dialog" },
    { when: "All about one row of a list", use: "sheet" },
    { when: "Settings one comes back to", use: "settings-group" },
  ],
};
export const examples = [
  { id: "guardrail", title: "Add a guardrail", fn: "Guardrail" },
  { id: "result", title: "Opened by its button; the next opening starts afresh", fn: "WithResult" },
  { id: "list", title: "From a list to one of several steps", fn: "FromAList" },
  { id: "step-heights", title: "Steps of different heights", fn: "StepHeights" },
];

function useGuardrail(start: { kind?: string; address?: string } = {}) {
  const [kind, setKind] = useState(start.kind ?? "service");
  const [address, setAddress] = useState(start.address ?? "");
  const steps: DialogStep[] = [
    {
      id: "kind",
      title: "How does it check?",
      description: "Your own service gets every request; built-in rules run in Kaeso.",
      content: (
        <RadioGroup variant="cards" aria-label="How does it check?" value={kind} onValueChange={setKind}>
          <Radio value="service" label="Your service" description="Allows, blocks or rewrites each request." />
          <Radio value="rules" label="Built-in rules" description="Find secrets and personal data." />
        </RadioGroup>
      ),
    },
    kind === "service"
      ? {
          id: "where",
          title: "Where does Kaeso ask?",
          description: "Kaeso posts each request there and signs it.",
          blockedReason: address.trim() ? undefined : "Enter the address",
          content: <Input label="Address" placeholder="https://guard.example.com/check" value={address} onChange={(e) => setAddress(e.target.value)} />,
        }
      : {
          id: "rules",
          title: "What do the rules find?",
          description: "They read requests, tool calls and tool results.",
          content: (
            <CheckboxGroup aria-label="Rules" defaultValue={["secrets"]}>
              <Checkbox value="secrets" label="Secrets" />
              <Checkbox value="emails" label="Email addresses" />
              <Checkbox value="cards" label="Card numbers" />
            </CheckboxGroup>
          ),
        },
  ];
  return steps;
}
export function Guardrail() {
  const steps = useGuardrail({ address: "https://guard.example.com/check" });
  return <StepDialog inline title="Add guardrail" steps={steps} submitLabel="Add guardrail" onSubmit={() => toast.success("Guardrail added")} />;
}

const expiry = [
  { value: "30", label: "In 30 days" },
  { value: "90", label: "In 90 days" },
  { value: "never", label: "Never" },
];
function KeyFlow({ open, onClose }: { open: boolean; onClose: () => void }) {
  const [name, setName] = useState("");
  const [created, setCreated] = useState(false);
  return (
    <StepDialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      title="Create key"
      submitLabel="Create key"
      onSubmit={() => setCreated(true)}
      steps={[
        {
          id: "name",
          title: "What is it for?",
          description: "Shown in request logs and alerts.",
          blockedReason: name.trim() ? undefined : "Enter a name",
          content: <Input aria-label="Name" placeholder="checkout-web" value={name} onChange={(e) => setName(e.target.value)} autoFocus />,
        },
        {
          id: "expiry",
          title: "When does it expire?",
          content: <Select aria-label="Expires" options={expiry} defaultValue="90" fullWidth />,
        },
      ]}
      result={
        created
          ? {
              title: "Key created",
              description: "Copy the key now: it's shown once, and Kaeso keeps only a hash of it.",
              size: "lg",
              content: <SecretReveal secret={SECRET} name={name.trim()} baseUrl="https://kaeso.example.com" model="gpt-6-luna" />,
              footer: <Button onClick={onClose}>Done</Button>,
            }
          : undefined
      }
    />
  );
}
export function WithResult() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button variant="primary" onClick={() => setOpen(true)}>
        Create key
      </Button>
      <DialogScope open={open}>
        <KeyFlow open={open} onClose={() => setOpen(false)} />
      </DialogScope>
    </>
  );
}

function useModelSteps({ view, setView, model, setModel }: { view: string; setView: (v: string) => void; model: string; setModel: (id: string) => void }) {
  const [query, setQuery] = useState("");
  const [custom, setCustom] = useState("");
  const m = models.find((x) => x.model === model);
  const list: DialogStep = {
    id: "list",
    description: "Pick a model from the KPMR catalogue.",
    toolbar: (
      <Input type="search" size="sm" aria-label="Search models" placeholder="Search" value={query} onChange={(e) => setQuery(e.target.value)} data-autofocus />
    ),
    content: (
      <List
        aria-label="Models in KPMR"
        density="compact"
        items={models
          .filter((x) => x.model.includes(query.trim().toLowerCase()))
          .map((x) => ({
            id: x.model,
            textValue: x.model,
            title: <ModelLabel provider={x.provider} providerName={providerNames[x.provider]} model={x.model} name={x.name} />,
          }))}
        onOpen={(item) => {
          setModel(item.id);
          setView("review");
        }}
      />
    ),
    footerStart: (
      <Button variant="ghost" leadingIcon={icons.add} onClick={() => setView("custom")}>
        Add a custom model
      </Button>
    ),
  };
  const next: Record<string, DialogStep> = {
    review: {
      id: "review",
      title: `Review ${model}`,
      description: "Prices come from KPMR; you can override them.",
      content: m && (
        <KeyValue
          items={[
            { label: "Input", value: `$${m.input} / M` },
            { label: "Output", value: `$${m.output} / M` },
            { label: "Context", value: `${m.context.toLocaleString("en-US")} tokens` },
          ]}
        />
      ),
    },
    custom: {
      id: "custom",
      title: "Add a custom model",
      description: "The id the provider knows the model by.",
      blockedReason: custom.trim() ? undefined : "Enter the model id",
      content: <Input label="Model id" placeholder="acme-internal-1" value={custom} onChange={(e) => setCustom(e.target.value)} />,
    },
  };
  const chosen = next[view];
  return { steps: chosen ? [list, chosen] : [list], picked: view === "custom" ? custom.trim() : model };
}
function ModelFlow({ open, onClose }: { open: boolean; onClose: () => void }) {
  const [view, setView] = useState("list");
  const [model, setModel] = useState("");
  const { steps, picked } = useModelSteps({ view, setView, model, setModel });
  return (
    <StepDialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      size="md"
      title="Add model"
      counted={false}
      steps={steps}
      step={view}
      onStepChange={setView}
      unsaved={null}
      submitLabel={view === "list" ? undefined : "Add model"}
      onSubmit={() => {
        if (view === "list") return;
        onClose();
        toast.success(`Added ${picked}`);
      }}
    />
  );
}
export function FromAList() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button variant="primary" onClick={() => setOpen(true)}>
        Add model
      </Button>
      <DialogScope open={open}>
        <ModelFlow open={open} onClose={() => setOpen(false)} />
      </DialogScope>
    </>
  );
}

const periods = [
  { value: "day", label: "Each day" },
  { value: "month", label: "Each month" },
];
const members = [
  { value: "ana", label: "Ana Ruiz" },
  { value: "deploy-bot", label: "deploy-bot (service account)" },
  { value: "jon", label: "Jon Park" },
];
const covered = [
  "claude-opus-5-6",
  "claude-sonnet-5-6",
  "claude-haiku-5-5",
  "claude-sonnet-5-6",
  "claude-haiku-5-5",
  "claude-opus-5-6",
  "gpt-6.2-sol",
  "gpt-6-luna",
  "gpt-5.6",
  "gpt-5.4-mini",
  "gpt-5.4-nano",
  "gpt-6.2-sol",
  "gpt-6-luna",
  "gpt-6.1-terra",
  "gemini-3-pro",
  "gemini-3-flash",
  "gemini-2.5-pro",
  "gemini-2.5-flash",
  "mistral-large-3",
  "mistral-medium-3",
  "codestral-2",
  "llama-4-maverick",
  "llama-4-scout",
  "deepseek-v4",
];
function limitSteps(level: string, setLevel: (v: string) => void): DialogStep[] {
  return [
    {
      id: "who",
      title: "Who does it apply to?",
      description: "A request passes its key's, its member's and the project's limits.",
      content: (
        <div className="flex flex-col gap-12">
          <Segmented
            aria-label="Applies to"
            value={level}
            onValueChange={setLevel}
            options={[
              { value: "project", label: "Project" },
              { value: "member", label: "Member" },
            ]}
            fullWidth
          />
          {level === "member" && <Select aria-label="Member or service account" placeholder="Choose a member" options={members} fullWidth />}
        </div>
      ),
    },
    {
      id: "limit",
      title: "What's the limit?",
      description: "Budgets refuse requests once used up; an alert comes first.",
      content: (
        <div className="flex flex-col gap-20">
          <Segmented
            aria-label="Kind"
            defaultValue="budget"
            options={[
              { value: "budget", label: "Spend budget" },
              { value: "rate", label: "Rate limit" },
            ]}
            fullWidth
          />
          <Input label="Amount" prefix="$" defaultValue="500" inputMode="decimal" />
          <Select label="Resets" options={periods} defaultValue="month" fullWidth />
          <Input label="Alert at" description="Owners get an email when spend passes it." suffix="%" defaultValue="80" inputMode="numeric" />
        </div>
      ),
    },
    {
      id: "models",
      title: "Which models does it cover?",
      description: "Requests to other models pass without it.",
      content: (
        <CheckboxGroup aria-label="Models" defaultValue={covered.slice(0, 3)} className="flex flex-col">
          {covered.map((m) => (
            <Checkbox key={m} value={m} label={<span className="mono">{m}</span>} />
          ))}
        </CheckboxGroup>
      ),
    },
  ];
}
export function StepHeights() {
  const [open, setOpen] = useState(false);
  const [level, setLevel] = useState("project");
  return (
    <>
      <Button variant="primary" onClick={() => (setLevel("project"), setOpen(true))}>
        Add limit
      </Button>
      <StepDialog
        open={open}
        onOpenChange={setOpen}
        title="Add limit"
        size="md"
        submitLabel="Add limit"
        onSubmit={() => {
          setOpen(false);
          toast.success("Limit added");
        }}
        steps={limitSteps(level, setLevel)}
      />
    </>
  );
}

export const kinds = [
  { name: "Counted", says: "where one can tell how many questions there are", fn: "Counted" },
  { name: "Without a count", says: "while the answer decides what is asked next", fn: "Uncounted" },
  { name: "A list first", says: "to choose one thing, look at it and add it", fn: "AListFirst", wide: true },
  { name: "With a result", says: "that is shown once, in the place of the questions", fn: "Created" },
  { name: "Ending in red", says: "when its last step deletes", fn: "Deleting" },
];
export const conditions = [
  { name: "Not answered yet", fn: "Blocked" },
  { name: "Refused", fn: "Refused" },
  { name: "Busy", fn: "Busy" },
];
export function Counted() {
  return <StepDialog inline title="Add guardrail" steps={useGuardrail()} submitLabel="Add guardrail" />;
}
export function Uncounted() {
  const [provider, setProvider] = useState("openai");
  return (
    <StepDialog
      inline
      title="Add provider key"
      counted={false}
      submitLabel="Add key"
      steps={[
        {
          id: "provider",
          title: "Which provider is the key for?",
          content: (
            <RadioGroup variant="cards" aria-label="Provider" value={provider} onValueChange={setProvider}>
              <Radio value="openai" label="OpenAI" />
              <Radio value="anthropic" label="Anthropic" />
              <Radio value="mistral" label="Mistral" />
            </RadioGroup>
          ),
        },
        { id: "key", title: `Paste your ${providerNames[provider] ?? ""} key`, content: <Input aria-label="API key" placeholder="sk-…" type="password" /> },
      ]}
    />
  );
}
export function AListFirst() {
  const [view, setView] = useState("list");
  const [model, setModel] = useState("");
  const { steps } = useModelSteps({ view, setView, model, setModel });
  return (
    <StepDialog
      inline
      size="md"
      title="Add model"
      counted={false}
      steps={steps}
      step={view}
      onStepChange={setView}
      submitLabel={view === "list" ? undefined : "Add model"}
    />
  );
}
export function Deleting() {
  return (
    <StepDialog
      inline
      title="Delete organization"
      tone="danger"
      submitLabel="Delete organization"
      defaultStep={1}
      steps={[
        { id: "why", title: "Why are you leaving?", content: <Input aria-label="Reason" defaultValue="Moving to one organization" /> },
        {
          id: "confirm",
          title: "Delete Northwind Labs?",
          description: "Its projects, keys and logs are deleted after 30 days.",
          content: <Input label="Type Northwind Labs to confirm" defaultValue="Northwind Labs" />,
        },
      ]}
    />
  );
}
export function Created() {
  return (
    <StepDialog
      inline
      title="Create key"
      steps={[{ id: "name", content: null }]}
      result={{
        title: "Key created",
        description: "Copy the key now: it's shown once.",
        size: "md",
        content: <SecretReveal secret={SECRET} name="checkout-web" baseUrl="https://kaeso.example.com" snippets={false} />,
        footer: <Button>Done</Button>,
      }}
    />
  );
}
function KeyStep({ name, error, reason, submitting }: { name: string; error?: string; reason?: string; submitting?: boolean }) {
  return (
    <StepDialog
      inline
      title="Create key"
      submitLabel="Create key"
      submitting={submitting}
      defaultStep={submitting ? 1 : 0}
      steps={[
        {
          id: "name",
          title: "What is it for?",
          description: "Shown in request logs and alerts.",
          blockedReason: reason,
          content: <Input aria-label="Name" placeholder="checkout-web" defaultValue={name} error={error} />,
        },
        { id: "expiry", title: "When does it expire?", content: <Select aria-label="Expires" options={expiry} defaultValue="90" fullWidth /> },
      ]}
    />
  );
}
export function Blocked() {
  return <KeyStep name="" reason="Enter a name" />;
}
export function Refused() {
  return <KeyStep name="support-bot" error="Another key has this name." />;
}
export function Busy() {
  return <KeyStep name="checkout-web" submitting />;
}
export function States() {
  return (
    <>
      <StateSection title="First and later steps">
        <div className="flex flex-col gap-24">
          <Counted />
          <StepDialog inline size="md" title="Add limit" submitLabel="Add limit" steps={limitSteps("project", () => undefined)} />
          <StepDialog inline size="md" title="Add limit" submitLabel="Add limit" defaultStep={1} steps={limitSteps("project", () => undefined)} />
          <Deleting />
        </div>
      </StateSection>
      <StateSection title="Without a count: a question, a list, what was chosen">
        <div className="flex flex-col gap-24">
          <Uncounted />
          <AListFirst />
          <StepDialog
            inline
            size="md"
            title="Add model"
            counted={false}
            submitLabel="Add model"
            defaultStep={1}
            steps={[
              { id: "list", content: null },
              {
                id: "review",
                title: "Review gpt-6-luna",
                description: "Prices come from KPMR; you can override them.",
                content: <Input label="Display name" defaultValue="GPT-6 Luna" />,
              },
            ]}
          />
        </div>
      </StateSection>
      <StateSection title="Not answered yet, refused, busy, result">
        <div className="flex flex-col gap-24">
          <Blocked />
          <Refused />
          <Busy />
          <Created />
        </div>
      </StateSection>
      <StateSection title="Long words, own actions, no main button">
        <div className="flex flex-col gap-24">
          <StepDialog
            inline
            title="Einen Identitätsanbieter für die ganze Organisation verbinden"
            submitLabel="Verbinden"
            steps={[
              { id: "a", title: "Wo steht der Anmeldedienst mit der Weiterleitungsadresse?", content: <Input aria-label="Adresse" /> },
              { id: "b", title: "Domains", content: null },
            ]}
          />
          <StepDialog
            inline
            title="Add models"
            submitLabel="Add 2 models"
            steps={[
              {
                id: "list",
                description: "Search KPMR.",
                toolbar: <Input type="search" size="sm" aria-label="Search models" placeholder="Search" />,
                content: <p className="text-body text-fg-secondary">claude-sonnet-5-6 and gpt-6-luna are chosen.</p>,
                actions: <Button variant="ghost">Clear selection</Button>,
              },
            ]}
          />
          <StepDialog
            inline
            title="Add models"
            counted={false}
            defaultStep={1}
            steps={[
              { id: "list", content: null },
              {
                id: "lines",
                title: "Model lines",
                description: "Names that always call the newest model.",
                content: <p className="text-body text-fg">gpt-latest</p>,
              },
            ]}
          />
        </div>
      </StateSection>
    </>
  );
}
