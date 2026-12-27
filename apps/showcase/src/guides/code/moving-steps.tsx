import { useState } from "react";
import { Input, List, StepDialog } from "@logicplanes/kaeso-ui";

const models = [
  { id: "gpt-5", title: "gpt-5" },
  { id: "claude-sonnet-5-5", title: "claude-sonnet-5-5" },
];

export function AddModel({ onAdd }: { onAdd: (model: string) => void }) {
  const [model, setModel] = useState("");
  const [step, setStep] = useState("list");
  const open = (id: string) => {
    setModel(id);
    setStep("review");
  };
  const list = { id: "list", content: <List aria-label="Models" items={models} onOpen={(item) => open(item.id)} /> };
  const review = { id: "review", title: `Review ${model}`, content: <Input label="Display name" defaultValue={model} /> };
  return (
    <StepDialog
      open
      title="Add model"
      counted={false}
      steps={model ? [list, review] : [list]}
      step={step}
      onStepChange={setStep}
      submitLabel={step === "review" ? "Add model" : undefined}
      onSubmit={() => onAdd(model)}
    />
  );
}
