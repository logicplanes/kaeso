import { useState, type ReactNode } from "react";
import { Button, Checkbox, CheckboxGroup, Field, Icon, Input, Menu, PageHeader, ProviderBadge, Select, icons } from "@logicplanes/kaeso-ui";
import { FlowCanvas, type FlowCanvasNode } from "@logicplanes/kaeso-ui/flow-canvas";
import { providerNames } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "FlowCanvas",
  description: "The way a request takes through Kaeso, drawn from top to bottom: to build it step by step, to follow a request on it, or just to show it.",
  group: "Requests and routes",
  entry: "flow-canvas",
  import: "FlowCanvas",
  barrel: false,
  keyboard: [
    ["Tab", "Reaches the route as one stop, on the selected step or the start"],
    ["↑ ↓", "Moves to the step above or to the first one below"],
    ["← →", "Moves between branches of one step"],
    ["Home, End", "Moves to the start or the last step"],
    ["Enter, Space", "Selects the step, or opens an open slot's menu"],
    ["Escape", "Clears the selection"],
    ["Delete", "Removes the step; the focus goes to the one above"],
    ["Shift F10", "Opens the step's actions"],
    ["+ − 0", "Zooms in, out, and shows the whole route"],
  ],
  a11y: [
    "The route is a named tree: each step is a tree item with its level and position among its branches, and the tree's description lists the keys.",
    "Every connection is also written out for screen readers, such as “gpt-6.2-sol to claude-sonnet-5-6, Fallback” or “x-plan is paid to gpt-6.2-sol, Then”.",
    "A step's status is a word, never a color alone: a removed model says so, a sent request's answer reads “529 Overloaded” or “200 OK”, and the tree is marked busy while the request is on its way.",
    "The focus stays in the route: on a step just added, or on the one above a step just removed.",
    "The buttons on the lines are for the pointer; from the keyboard, a step's actions (Shift F10) carry the same choices.",
    "Read only, it is a figure with a name; where it is wider than its place it takes the focus, and the arrow keys scroll it.",
  ],
  instead: [
    { when: "How long each part of one request took", use: "waterfall" },
    { when: "Steps that someone goes through one after another", use: "step-dialog" },
    { when: "How traffic or cost splits into shares", use: "share-bar" },
  ],
};

export const examples = [
  { id: "editor", title: "Edit a route", fn: "Editor", minHeight: 480 },
  {
    id: "large",
    title: "A large route",
    description:
      "The first view starts where the route does, at a size one can read. Drag or scroll to move around, or show all of it with the button at the foot.",
    fn: "Large",
    minHeight: 480,
  },
];
export const kinds = [
  { name: "Only to look at", says: "in a text or a card, as high as the route is", fn: "Drawing", wide: true },
  { name: "With one request's path", says: "to see before sending which steps it takes and which model is tried first", fn: "Traced", wide: true },
  { name: "With its answers", says: "to see where a request failed and which model took over", fn: "Sent", wide: true },
];
export const conditions = [
  { name: "A model that is gone", fn: "Removed" },
  { name: "No model chosen yet", fn: "Unchosen" },
  { name: "A request on its way", fn: "Busy" },
];

type Step =
  | { id: string; type: "model"; provider: string; model: string; fallback?: Step | undefined; status?: FlowCanvasNode["status"] }
  | { id: string; type: "condition"; rule: string; matched: Step; otherwise: Step }
  | { id: string; type: "split"; branches: { weight: number; step: Step }[] };

let next = 100;
type ModelStep = Extract<Step, { type: "model" }>;
const fresh = (provider = "anthropic", model = "claude-haiku-5-5"): ModelStep => ({ id: `s${next++}`, type: "model", provider, model });

function toNode(step: Step): FlowCanvasNode {
  if (step.type === "model")
    return {
      id: step.id,
      kind: "Model",
      title: step.model,
      subtitle: providerNames[step.provider],
      leading: <ProviderBadge provider={step.provider} name={providerNames[step.provider]} size="sm" />,
      terminal: true,
      status: step.status,
      children: [
        {
          id: `fallback:${step.id}`,
          label: "Fallback",
          variant: "fallback",
          addLabel: `Add a fallback to ${step.model}`,
          ...(step.fallback ? { node: toNode(step.fallback), insertLabel: `Insert a step before ${step.fallback.id}` } : {}),
        },
      ],
    };
  if (step.type === "condition")
    return {
      id: step.id,
      kind: "Condition",
      title: step.rule,
      subtitle: "1 rule",
      leading: <Icon icon={icons.condition} size="sm" />,
      children: [
        { id: `then:${step.id}`, label: "Then", node: toNode(step.matched) },
        { id: `else:${step.id}`, label: "Else", node: toNode(step.otherwise) },
      ],
    };
  return {
    id: step.id,
    kind: "Split",
    title: "By caller",
    subtitle: `${step.branches.length} branches`,
    leading: <Icon icon={icons.split} size="sm" />,
    children: step.branches.map((b, i) => ({ id: `branch:${step.id}:${i}`, label: `${b.weight}%`, node: toNode(b.step) })),
  };
}

const startNode = (alias: string, step: Step): FlowCanvasNode => ({
  id: "start",
  kind: "Start",
  title: alias,
  leading: <Icon icon={icons.alias} size="sm" />,
  children: [{ id: "root", node: toNode(step) }],
});

const basic: Step = {
  id: "s1",
  type: "condition",
  rule: "x-plan is paid",
  matched: { id: "s2", type: "model", provider: "anthropic", model: "claude-opus-5-6" },
  otherwise: { id: "s3", type: "model", provider: "openai", model: "gpt-6-luna" },
};

function edit(step: Step, edge: string, insert: boolean, kind: "model" | "condition" | "split"): Step {
  const wrap = (s: Step): Step =>
    kind === "model"
      ? { ...fresh("openai", "gpt-6.2-sol"), fallback: s }
      : kind === "condition"
        ? { id: `s${next++}`, type: "condition", rule: "Uses images", matched: s, otherwise: fresh() }
        : {
            id: `s${next++}`,
            type: "split",
            branches: [
              { weight: 50, step: s },
              { weight: 50, step: fresh() },
            ],
          };
  const visit = (s: Step): Step => {
    if (s.type === "model") {
      if (edge === `fallback:${s.id}`)
        return insert && s.fallback ? { ...s, fallback: wrap(s.fallback) } : { ...s, fallback: kind === "model" ? fresh() : wrap(fresh()) };
      return s.fallback ? { ...s, fallback: visit(s.fallback) } : s;
    }
    if (s.type === "condition") {
      if (edge === `then:${s.id}`) return { ...s, matched: wrap(s.matched) };
      if (edge === `else:${s.id}`) return { ...s, otherwise: wrap(s.otherwise) };
      return { ...s, matched: visit(s.matched), otherwise: visit(s.otherwise) };
    }
    return { ...s, branches: s.branches.map((b, i) => (edge === `branch:${s.id}:${i}` ? { ...b, step: wrap(b.step) } : { ...b, step: visit(b.step) })) };
  };
  return edge === "root" ? wrap(step) : visit(step);
}

function remove(step: Step, id: string): Step {
  if (step.type === "model") {
    if (step.fallback?.id === id) return { ...step, fallback: step.fallback.type === "model" ? step.fallback.fallback : undefined };
    return step.fallback ? { ...step, fallback: remove(step.fallback, id) } : step;
  }
  if (step.type === "condition") return { ...step, matched: remove(step.matched, id), otherwise: remove(step.otherwise, id) };
  return { ...step, branches: step.branches.map((b) => ({ ...b, step: remove(b.step, id) })) };
}

const support: Step = {
  id: "t1",
  type: "condition",
  rule: "x-plan is enterprise",
  matched: {
    id: "t2",
    type: "model",
    provider: "anthropic",
    model: "claude-sonnet-5-6",
    fallback: { id: "t3", type: "model", provider: "openai", model: "gpt-6.2-sol" },
  },
  otherwise: {
    id: "t4",
    type: "split",
    branches: [
      { weight: 80, step: { id: "t5", type: "model", provider: "openai", model: "gpt-6-luna" } },
      { weight: 20, step: { id: "t6", type: "model", provider: "anthropic", model: "claude-haiku-5-5" } },
    ],
  },
};

const find = (step: Step, id: string | null): Step | undefined => {
  if (step.id === id) return step;
  const below = step.type === "model" ? [step.fallback] : step.type === "condition" ? [step.matched, step.otherwise] : step.branches.map((b) => b.step);
  return below.flatMap((s) => (s && find(s, id)) ?? [])[0];
};

function Settings({ step, onRemove }: { step: Step | undefined; onRemove: () => void }) {
  if (!step)
    return (
      <FlowCanvas.Panel title="Alias" description="Apps send its name as model, and the route picks the model that answers.">
        <Input label="Name" defaultValue="fast" />
      </FlowCanvas.Panel>
    );
  const gone = <Button variant="ghost" size="sm" icon={icons.delete} aria-label="Remove step" onClick={onRemove} />;
  if (step.type === "condition")
    return (
      <FlowCanvas.Panel title="Condition" description="Requests that match the rule take Then; every other request takes Else." actions={gone}>
        <Input label="Rule" defaultValue={step.rule} />
      </FlowCanvas.Panel>
    );
  if (step.type === "split")
    return (
      <FlowCanvas.Panel title="Split" description="Each caller stays on one branch." actions={gone}>
        {step.branches.map((b, i) => (
          <Input key={i} label={`Branch ${i + 1}`} defaultValue={`${b.weight}%`} />
        ))}
      </FlowCanvas.Panel>
    );
  return (
    <FlowCanvas.Panel title="Model" actions={gone}>
      <Select label="Model" defaultValue={step.model} options={[{ value: step.model, label: step.model }]} />
      <Field label="Fall back when">
        <CheckboxGroup aria-label="Fall back when" defaultValue={["unavailable", "limited"]}>
          <Checkbox value="unavailable" label="The provider is unavailable" />
          <Checkbox value="limited" label="A rate limit or budget is reached" />
          <Checkbox value="unsupported" label="The model can't take the request" />
        </CheckboxGroup>
      </Field>
    </FlowCanvas.Panel>
  );
}

export function Editor() {
  const [route, setRoute] = useState<Step>(basic);
  const [selected, setSelected] = useState<string | null>("s2");
  const removeStep = (id: string) => {
    setRoute((r) => remove(r, id));
    setSelected(null);
  };
  return (
    <div className="flex h-480 w-full flex-col overflow-hidden rounded-frame bg-panel shadow-frame">
      <PageHeader
        title="fast"
        start={<Button variant="ghost" size="sm" icon={icons.chevronLeft} aria-label="Back to aliases" />}
        actions={
          <Button variant="primary" size="sm">
            Save
          </Button>
        }
      />
      <FlowCanvas
        aria-label="Route of fast"
        root={startNode("fast", route)}
        selected={selected}
        onSelect={(id) => setSelected(id === "start" ? null : id)}
        onDelete={removeStep}
        addMenu={({ edge, insert }) =>
          (["model", "condition", "split"] as const).map((kind) => (
            <Menu.Item
              key={kind}
              icon={icons[kind]}
              onClick={() => {
                const added = `s${next}`;
                setRoute((r) => edit(r, edge, insert, kind));
                setSelected(added);
              }}
            >
              {{ model: "Try a model", condition: "Branch on a condition", split: "Split the traffic" }[kind]}
            </Menu.Item>
          ))
        }
        nodeActions={(id) =>
          id === "start" ? null : (
            <Menu.Item icon={icons.delete} variant="danger" onClick={() => removeStep(id)}>
              Remove step
            </Menu.Item>
          )
        }
        inspectorLabel="Step settings"
        inspector={<Settings key={selected} step={find(route, selected)} onRemove={() => selected && removeStep(selected)} />}
      />
    </div>
  );
}

export function Drawing() {
  return <FlowCanvas readOnly background="plain" aria-label="Route of support" root={startNode("support", support)} />;
}

const tries = (node: FlowCanvasNode, order: Record<string, number>): FlowCanvasNode => ({
  ...node,
  ...(order[node.id] ? { badge: `Try ${order[node.id]}` } : {}),
  ...(node.children ? { children: node.children.map((e) => (e.node ? { ...e, node: tries(e.node, order) } : e)) } : {}),
});

export function Traced() {
  return (
    <FlowCanvas
      readOnly
      aria-label="Path of a request through support"
      root={tries(startNode("support", support), { t2: 1, t3: 2 })}
      trace={["start", "t1", "t2", "t3"]}
    />
  );
}

const answered = (node: FlowCanvasNode, outcomes: Record<string, { tone: "success" | "danger"; label: string }>): FlowCanvasNode => ({
  ...node,
  ...(outcomes[node.id] ? { status: outcomes[node.id] } : {}),
  ...(node.children
    ? {
        children: node.children.map((e) => {
          if (!e.node) return e;
          const tone = outcomes[e.node.id]?.tone;
          return { ...e, ...(tone ? { tone } : {}), node: answered(e.node, outcomes) };
        }),
      }
    : {}),
});

export function Sent() {
  return (
    <FlowCanvas
      readOnly
      aria-label="Answers to a request through support"
      root={answered(startNode("support", support), {
        t2: { tone: "danger", label: "529 Overloaded" },
        t3: { tone: "success", label: "200 OK" },
      })}
      trace={["start", "t1", "t2", "t3"]}
    />
  );
}

const one = (step: Partial<ModelStep>): FlowCanvasNode => startNode("legacy", { id: "r1", type: "model", provider: "openai", model: "gpt-4o", ...step });

export function Removed() {
  return <FlowCanvas readOnly background="plain" aria-label="Route of legacy" root={one({ status: { tone: "danger", label: "Model removed" } })} />;
}
export function Unchosen() {
  const root = startNode("legacy", fresh());
  const node: FlowCanvasNode = {
    id: "r1",
    kind: "Model",
    title: "No model yet",
    leading: <Icon icon={icons.model} size="sm" />,
    status: { tone: "warning", label: "Choose a model" },
  };
  return <FlowCanvas readOnly background="plain" aria-label="Route of a new alias" root={{ ...root, title: "New alias", children: [{ id: "root", node }] }} />;
}
export function Busy() {
  return <FlowCanvas readOnly background="plain" busy aria-label="A request on its way to gpt-4o" root={one({})} trace={["start", "r1"]} />;
}
export function Long() {
  return (
    <FlowCanvas
      readOnly
      background="plain"
      aria-label="Route to a model with a long name"
      root={one({ provider: "groq", model: "llama-4-maverick-17b-128e-instruct" })}
    />
  );
}

function Frame({ children }: { children: ReactNode }) {
  return <div className="h-480 w-full overflow-hidden rounded-frame shadow-frame">{children}</div>;
}

export function Large() {
  const chain = (id: string, models: [string, string][]): Step => {
    const [first, ...rest] = models;
    return { id, type: "model", provider: first![0], model: first![1], ...(rest.length ? { fallback: chain(`${id}x`, rest) } : {}) };
  };
  const route: Step = {
    id: "l1",
    type: "condition",
    rule: "Input over 100,000 tokens",
    matched: chain("l2", [
      ["anthropic", "claude-sonnet-5-6"],
      ["openai", "gpt-6.2-sol"],
    ]),
    otherwise: {
      id: "l3",
      type: "split",
      branches: [
        {
          weight: 70,
          step: chain("l4", [
            ["openai", "gpt-6-luna"],
            ["anthropic", "claude-haiku-5-5"],
            ["groq", "llama-3.3-70b-versatile"],
          ]),
        },
        {
          weight: 20,
          step: {
            id: "l5",
            type: "condition",
            rule: "Uses tools",
            matched: chain("l6", [["deepseek", "deepseek-chat"]]),
            otherwise: chain("l7", [
              ["mistral", "mistral-large-latest"],
              ["cerebras", "gpt-oss-120b"],
            ]),
          },
        },
        { weight: 10, step: chain("l8", [["moonshotai", "kimi-k2"]]) },
      ],
    },
  };
  return (
    <Frame>
      <FlowCanvas aria-label="Route of everything" root={startNode("everything", route)} />
    </Frame>
  );
}

export function States() {
  const menu = () => <Menu.Item onClick={() => undefined}>Model</Menu.Item>;
  const state = (title: string, force: string | undefined, extra?: { selected?: string; status?: FlowCanvasNode["status"] }) => {
    const root = one({ status: extra?.status });
    const [edge] = root.children!;
    return (
      <StateSection key={title} title={title}>
        <div className="h-320 w-full overflow-hidden rounded-frame shadow-frame">
          <FlowCanvas
            aria-label={title}
            root={{ ...root, children: [{ ...edge!, node: { ...edge!.node!, "data-force": force } }] }}
            addMenu={menu}
            nodeActions={(id) => (id === "start" ? null : <Menu.Item>Remove step</Menu.Item>)}
            onSelect={() => undefined}
            selected={extra?.selected}
          />
        </div>
      </StateSection>
    );
  };
  return (
    <>
      {state("Rest", undefined)}
      {state("Hover", "hover")}
      {state("Pressed", "pressed")}
      {state("Focus", "focus")}
      {state("Selected", undefined, { selected: "r1" })}
      {state("Selected, its model removed", undefined, { selected: "r1", status: { tone: "danger", label: "Model removed" } })}
      <StateSection title="Nothing added yet">
        <div className="h-320 w-full overflow-hidden rounded-frame shadow-frame">
          <FlowCanvas
            aria-label="Route of a new alias"
            root={{ id: "start", kind: "Start", title: "New alias", children: [{ id: "root", label: "First step", addLabel: "Add the first step" }] }}
            addMenu={menu}
          />
        </div>
      </StateSection>
      <StateSection title="One request's path">
        <Traced />
      </StateSection>
      <StateSection title="Its answers">
        <Sent />
      </StateSection>
      <StateSection title="Narrower than the route: it scrolls sideways with a fade and takes focus">
        <div className="w-400 max-w-full">
          <Drawing />
        </div>
      </StateSection>
      <StateSection title="Alone">
        <div className="grid gap-40 sm:grid-cols-2">
          <Removed />
          <Unchosen />
          <Busy />
          <Long />
        </div>
      </StateSection>
    </>
  );
}
