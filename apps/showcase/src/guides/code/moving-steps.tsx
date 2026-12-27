import { useState } from "react";
import { Input, List, StepDialog } from "@logicplanes/kaeso-ui";

const models = [
  { id: "gpt-6.2-sol", title: "gpt-6.2-sol" },
  { id: "claude-sonnet-5-6", title: "claude-sonnet-5-6" },
];

export function AddModel({ open, onOpenChange, onAdd }: { open: boolean; onOpenChange: (open: boolean) => void; onAdd: (model: string) => void }) {
  const [model, setModel] = useState("");
  const [step, setStep] = useState("list");
  const choose = (id: string) => {
    setModel(id);
    setStep("review");
  };
  const list = { id: "list", content: <List aria-label="Models" items={models} onOpen={(item) => choose(item.id)} /> };
  const review = { id: "review", title: `Review ${model}`, content: <Input label="Display name" defaultValue={model} /> };
  return (
    <StepDialog
      open={open}
      onOpenChange={onOpenChange}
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
