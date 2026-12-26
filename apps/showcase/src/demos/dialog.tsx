import { useState } from "react";
import {
  Button,
  Checkbox,
  CheckboxGroup,
  Dialog,
  DialogScope,
  Input,
  SecretReveal,
  Segmented,
  Select,
  StepDialog,
  toast,
  type DialogStep,
} from "@logicplanes/kaeso-ui";
import { SECRET, projects } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Dialog",
  description:
    "A modal dialog: 440, 560 or 720 wide, radius 20; title, description, body, actions. Enter in a field and ⌘Enter submit. Longer forms use StepDialog: one question per step.",
  group: "Layers",
  entry: "dialog",
  import: "Dialog",
  keyboard: [
    ["Escape", "Closes and returns focus to the trigger"],
    ["Tab", "Moves within the dialog"],
    ["Enter", "Submits from a single-line field"],
    ["mod Enter", "Submits from anywhere in the dialog"],
  ],
  a11y: [
    "Focus moves into the dialog and returns to the trigger when it closes. It lands on the first field (or the control marked data-autofocus); without one, on the primary action, or on the safe one, such as Cancel, when the primary action destroys or is unavailable; then on the first control. On a touch screen a field to type in never takes it by itself, since that would bring the keyboard up; the dialog has it then.",
    "The title names the dialog; the description is its accessible description.",
    "The footer line appears only while content scrolls under it.",
    "In steps, Continue and Back move focus to the new step's first field, or by the same rule to its primary or safe action when it has none, and the step's number and question are announced.",
    "The dialog opens in the middle of the window and keeps its head there while its content changes: it grows or shrinks downwards to the new height from the size it has, and the body scrolls between the header and the footer when the content is taller than the screen. With reduced motion the size and the step change at once.",
  ],
};
export const examples = [
  { id: "form", title: "Create a key", fn: "Form" },
  { id: "steps", title: "In steps, one question at a time", fn: "Steps" },
  { id: "step-heights", title: "Steps of different heights", fn: "StepHeights" },
  { id: "result", title: "A key shown once; the next opening starts afresh", fn: "WithResult" },
  { id: "changing", title: "Content that grows and shrinks", fn: "Changing" },
  { id: "sizes", title: "Sizes", fn: "Sizes" },
];
const expiry = [
  { value: "30", label: "In 30 days" },
  { value: "90", label: "In 90 days" },
  { value: "never", label: "Never" },
];
export function Steps() {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  return (
    <>
      <Button variant="primary" onClick={() => (setName(""), setOpen(true))}>
        Create key
      </Button>
      <StepDialog
        open={open}
        onOpenChange={setOpen}
        title="Create key"
        submitLabel="Create key"
        onSubmit={() => {
          setOpen(false);
          toast.success(`Key ${name} created`);
        }}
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
            description: "Choose the shortest time the key is needed.",
            content: <Select aria-label="Expires" options={expiry} defaultValue="90" fullWidth />,
          },
        ]}
      />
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
const models = [
  "claude-opus-5-5",
  "claude-sonnet-5-5",
  "claude-haiku-5-5",
  "claude-sonnet-4-5",
  "claude-haiku-4-5",
  "claude-opus-4-1",
  "gpt-6-sol",
  "gpt-6-luna",
  "gpt-5.6",
  "gpt-5.4-mini",
  "gpt-5.4-nano",
  "gpt-5",
  "gpt-5-mini",
  "gpt-4.1-nano",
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
        <CheckboxGroup aria-label="Models" defaultValue={models.slice(0, 3)} className="flex flex-col">
          {models.map((m) => (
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
              content: <SecretReveal secret={SECRET} name={name.trim()} baseUrl="https://kaeso.example.com" model="gpt-5-mini" />,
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
export function Changing() {
  const [open, setOpen] = useState(false);
  const [email, setEmail] = useState("");
  const [tried, setTried] = useState(false);
  const [toProjects, setToProjects] = useState(false);
  const invalid = tried && !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(email);
  const send = () => {
    setTried(true);
    if (!/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(email)) return;
    setOpen(false);
    toast.success(`Invitation sent to ${email}`);
  };
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        if (o) {
          setEmail("");
          setTried(false);
          setToProjects(false);
        }
        setOpen(o);
      }}
      trigger={<Button variant="primary">Invite member</Button>}
      title="Invite member"
      description="The link works for 21 days."
      onSubmit={send}
      footer={
        <>
          <Dialog.Close>
            <Button>Cancel</Button>
          </Dialog.Close>
          <Button variant="primary" onClick={send}>
            Send invitation
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-20">
        <Input
          label="Email address"
          placeholder="ana@northwind.example"
          value={email}
          onChange={(e) => setEmail(e.target.value)}
          error={invalid ? "Enter a full address, like ana@northwind.example" : undefined}
          autoFocus
        />
        <Checkbox label="Add them to projects now" checked={toProjects} onCheckedChange={setToProjects} />
        {toProjects && (
          <CheckboxGroup aria-label="Projects" defaultValue={projects.slice(0, 1).map((p) => p.id)} className="flex flex-col">
            {projects.map((p) => (
              <Checkbox key={p.id} value={p.id} label={p.name} />
            ))}
          </CheckboxGroup>
        )}
      </div>
    </Dialog>
  );
}
export function Form() {
  const [open, setOpen] = useState(false);
  const create = () => {
    setOpen(false);
    toast.success("Key created");
  };
  return (
    <>
      <Dialog
        open={open}
        onOpenChange={setOpen}
        trigger={<Button variant="primary">Create key</Button>}
        title="Create key"
        description="Applications use this key to call the gateway."
        onSubmit={create}
        footer={
          <>
            <Dialog.Close>
              <Button>Cancel</Button>
            </Dialog.Close>
            <Button variant="primary" onClick={create} shortcut={["mod", "enter"]}>
              Create key
            </Button>
          </>
        }
      >
        <div className="flex flex-col gap-20">
          <Input label="Name" placeholder="checkout-web" autoFocus />
          <Select
            label="Expires"
            options={[
              { value: "never", label: "Never" },
              { value: "90", label: "In 90 days" },
            ]}
            defaultValue="90"
            fullWidth
          />
        </div>
      </Dialog>
    </>
  );
}
const sizes = [
  { size: "sm", open: "Open small dialog", width: "440" },
  { size: "md", open: "Open medium dialog", width: "560" },
  { size: "lg", open: "Open large dialog", width: "720" },
] as const;
export function Sizes() {
  return (
    <div className="flex flex-wrap gap-12">
      {sizes.map((s) => (
        <Dialog
          key={s.size}
          size={s.size}
          trigger={<Button>{s.open}</Button>}
          title={`${s.width} pixels wide`}
          description="Sizes are 440, 560 and 720 pixels."
        />
      ))}
    </div>
  );
}
const createKeyFooter = (
  <>
    <Button>Cancel</Button>
    <Button variant="primary">Create key</Button>
  </>
);
export function States() {
  return (
    <>
      <StateSection title="Inline frames">
        <div className="flex flex-col gap-24">
          <Dialog
            inline
            size="md"
            title="Create key"
            description="Applications use this key to call the gateway."
            footer={
              <>
                <Button>Cancel</Button>
                <Button variant="primary">Create key</Button>
              </>
            }
          >
            <div className="flex flex-col gap-20">
              <Input label="Name" defaultValue="checkout-web" />
              <Select label="Expires" options={[{ value: "90", label: "In 90 days" }]} defaultValue="90" fullWidth />
            </div>
          </Dialog>
          <StepDialog
            inline
            title="Create key"
            submitLabel="Create key"
            onSubmit={() => undefined}
            steps={[
              {
                id: "name",
                title: "What is it for?",
                description: "Shown in request logs and alerts.",
                content: <Input aria-label="Name" defaultValue="checkout-web" />,
              },
              { id: "expiry", title: "When does it expire?", content: <Select aria-label="Expires" options={expiry} defaultValue="90" fullWidth /> },
            ]}
          />
          <StepDialog inline size="md" title="Add limit" submitLabel="Add limit" onSubmit={() => undefined} steps={limitSteps("project", () => undefined)} />
          <StepDialog
            inline
            size="md"
            title="Add limit"
            submitLabel="Add limit"
            onSubmit={() => undefined}
            defaultStep={1}
            steps={limitSteps("project", () => undefined)}
          />
          <Dialog
            inline
            size="sm"
            title="Leave Support triage?"
            description="You lose access to its keys and logs until an owner invites you again."
            footer={
              <>
                <Button>Cancel</Button>
                <Button variant="primary">Leave project</Button>
              </>
            }
          />
        </div>
      </StateSection>
      <StateSection title="Busy, toolbar, footer start, without the close circle">
        <div className="flex flex-col gap-24">
          <Dialog
            inline
            busy
            title="Create key"
            description="Applications use this key to call the gateway."
            footer={
              <>
                <Button disabled>Cancel</Button>
                <Button variant="primary" loading>
                  Create key
                </Button>
              </>
            }
          >
            <Input label="Name" defaultValue="checkout-web" readOnly />
          </Dialog>
          <Dialog
            inline
            title="Add model"
            description="Pick a model from the KPMR catalogue."
            toolbar={<Input aria-label="Search models" placeholder="Search" />}
            footerStart={<Button variant="ghost">Add a custom model</Button>}
            footer={<Button variant="primary">Add model</Button>}
          >
            <p className="text-body text-fg-secondary">claude-sonnet-4-5, gpt-5-mini and 412 more.</p>
          </Dialog>
          <Dialog
            inline
            size="sm"
            hideClose
            title="Session expired"
            description="Sign in again to keep working."
            footer={<Button variant="primary">Sign in</Button>}
          />
        </div>
      </StateSection>
      <StateSection title="Body under the footer, an error">
        <div className="flex flex-col gap-24">
          <Dialog inline title="Add limit" description="Budgets refuse requests once used up." className="h-360" footer={createKeyFooter}>
            <div className="flex flex-col gap-20">
              <Input label="Amount" prefix="$" defaultValue="500" />
              <Input label="Alert at" suffix="%" defaultValue="180" error="Enter a percentage up to 100" />
              <Select label="Resets" options={periods} defaultValue="month" fullWidth />
            </div>
          </Dialog>
        </div>
      </StateSection>
      <StateSection title="Long words and narrow frames">
        <div className="flex flex-col gap-24">
          <Dialog
            inline
            size="sm"
            title="Retry req_01JAR4X2KQZ8M3N7P5V6W9Y2T4?"
            description="The request goes to anthropic/claude-sonnet-4-5-20250929 again with the same body."
            footer={
              <>
                <Button>Cancel</Button>
                <Button variant="primary">Retry request</Button>
              </>
            }
          />
          <Dialog inline title="Create key" description="Applications use this key to call the gateway." className="w-320" footer={createKeyFooter}>
            <Input label="Name" defaultValue="checkout-web" />
          </Dialog>
        </div>
      </StateSection>
      <StateSection title="Steps: last step, danger, submitting, result">
        <div className="flex flex-col gap-24">
          <StepDialog
            inline
            title="Delete organization"
            tone="danger"
            submitLabel="Delete organization"
            onSubmit={() => undefined}
            defaultStep={1}
            steps={[
              { id: "why", title: "Why are you leaving?", content: <Input aria-label="Reason" defaultValue="Moving to one organization" /> },
              {
                id: "confirm",
                title: "Delete Northwind Labs?",
                description: "Its projects, keys and logs are deleted after 30 days.",
                content: <Input aria-label="Organization name" defaultValue="Northwind Labs" />,
              },
            ]}
          />
          <StepDialog
            inline
            title="Create key"
            submitLabel="Create key"
            submitting
            onSubmit={() => undefined}
            defaultStep={1}
            steps={[
              { id: "name", title: "What is it for?", content: <Input aria-label="Name" defaultValue="checkout-web" /> },
              { id: "expiry", title: "When does it expire?", content: <Select aria-label="Expires" options={expiry} defaultValue="90" fullWidth /> },
            ]}
          />
          <StepDialog
            inline
            title="Create key"
            submitLabel="Create key"
            onSubmit={() => undefined}
            steps={[{ id: "name", title: "What is it for?", blockedReason: "Enter a name", content: <Input aria-label="Name" placeholder="checkout-web" /> }]}
          />
        </div>
      </StateSection>
    </>
  );
}
