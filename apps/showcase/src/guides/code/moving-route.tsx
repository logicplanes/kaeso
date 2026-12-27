import { FlowCanvas, type FlowCanvasNode } from "@logicplanes/kaeso-ui/flow-canvas";

const fallback: FlowCanvasNode = { id: "claude", kind: "Model", title: "claude-sonnet-5-6" };
const model: FlowCanvasNode = { id: "gpt", kind: "Model", title: "gpt-6.2-sol", children: [{ id: "gpt-claude", variant: "fallback", node: fallback }] };
const route: FlowCanvasNode = { id: "app", kind: "Alias", title: "support", children: [{ id: "app-gpt", node: model }] };

export function Route() {
  return <FlowCanvas readOnly background="plain" aria-label="Route of support" root={route} />;
}
