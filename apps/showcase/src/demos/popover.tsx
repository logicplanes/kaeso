import { useId, type ReactNode } from "react";
import { Button, Input, NumberInput, Popover, Segmented, Select, Switch, icons } from "@logicplanes/kaeso-ui";
import { keys } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Popover",
  description:
    "A few settings or a small form beside the button that opens them, with the page still in sight: the parameters of a prompt, the columns of a log.",
  group: "Layers",
  entry: "popover",
  import: "Popover",
  keyboard: [
    ["Enter Space", "Opens it from its button"],
    ["Tab", "Moves through it; a form keeps the focus inside"],
    ["Escape", "Closes and returns focus"],
  ],
  a11y: [
    "A dialog named by its title, or by an aria-label where the content says by itself what it is.",
    "With trapFocus the focus starts in the first field and stays inside, and a button that closes it stands beside the title. A form always has it.",
    "For a finger the focus starts on the popover itself, so no keyboard covers it before someone asks for one.",
    "Its title and its buttons stay in sight when there is more than fits.",
  ],
  instead: [
    { when: "Actions, or one choice from a list", use: "menu" },
    { when: "A form that needs all the attention", use: "dialog" },
    { when: "All about one row of a list", use: "sheet" },
    { when: "A word or a sentence on what something is", use: "tooltip" },
  ],
};
export const examples = [
  { id: "parameters", title: "Parameters of a prompt", fn: "Parameters" },
  { id: "form", title: "Opened by its button", fn: "Form" },
];

const EFFORTS = [
  { value: "default", label: "Model default" },
  { value: "low", label: "Low" },
  { value: "high", label: "High" },
];
export function Parameters() {
  return (
    <Popover inline trapFocus>
      <div className="flex w-320 max-w-full flex-col items-start gap-6">
        <Popover.Trigger>
          <Button size="sm" leadingIcon={icons.displayOptions}>
            Parameters
          </Button>
        </Popover.Trigger>
        <Popover.Content title="Parameters" width="sm">
          <div className="flex flex-col gap-16">
            <NumberInput label="Max output tokens" size="sm" align="start" defaultValue="4096" min="1" />
            <Select label="Reasoning effort" size="sm" fullWidth defaultValue="default" options={EFFORTS} />
            <Switch label="Stream the reply" defaultChecked />
          </div>
        </Popover.Content>
      </div>
    </Popover>
  );
}
export function Form() {
  const form = useId();
  return (
    <Popover trapFocus>
      <Popover.Trigger>
        <Button>Rename</Button>
      </Popover.Trigger>
      <Popover.Content
        title="Rename key"
        width="sm"
        footer={
          <>
            <Popover.Close>
              <Button size="sm">Cancel</Button>
            </Popover.Close>
            <Popover.Close>
              <Button size="sm" variant="primary" type="submit" form={form}>
                Save
              </Button>
            </Popover.Close>
          </>
        }
      >
        <form id={form} onSubmit={(e) => e.preventDefault()}>
          <Input label="Name" defaultValue="checkout-web" />
        </form>
      </Popover.Content>
    </Popover>
  );
}

export const kinds = [
  { name: "A small form", says: "that is saved or given up; its buttons stand at its foot", fn: "Rename" },
  { name: "Settings", says: "that apply at once, so no button has to be pressed", fn: "Settings" },
  { name: "From edge to edge", says: "for parts with a line between them, or a calendar", fn: "Edges" },
];
export const conditions = [
  { name: "Wrong", fn: "Wrong" },
  { name: "Busy", fn: "Busy" },
  { name: "More than fits", fn: "Long" },
];
function RenameKey({ busy = false, children }: { busy?: boolean; children: ReactNode }) {
  return (
    <Popover inline trapFocus>
      <Popover.Content
        title="Rename key"
        width="sm"
        footer={
          <>
            <Button size="sm" disabled={busy}>
              Cancel
            </Button>
            <Button size="sm" variant="primary" loading={busy}>
              Save
            </Button>
          </>
        }
      >
        {children}
      </Popover.Content>
    </Popover>
  );
}
export function Rename() {
  return (
    <RenameKey>
      <Input label="Name" defaultValue="checkout-web" />
    </RenameKey>
  );
}
export function Settings() {
  return (
    <Popover inline>
      <Popover.Content title="Display options" width="sm">
        <div className="flex flex-col gap-16">
          <Switch label="Show archived keys" />
          <Switch label="Show who made them" defaultChecked />
          <Switch label="Compact rows" />
        </div>
      </Popover.Content>
    </Popover>
  );
}
export function Edges() {
  return (
    <Popover inline>
      <Popover.Content title="Display options" padding="none" width="sm">
        <div className="px-20 pt-4 pb-16">
          <Segmented
            aria-label="View"
            size="sm"
            fullWidth
            defaultValue="list"
            options={[
              { value: "list", label: "List", icon: icons.list },
              { value: "board", label: "Board", icon: icons.board },
            ]}
          />
        </div>
        <div className="flex flex-col gap-16 px-20 pt-16 pb-20 hairline-t">
          <Switch label="Show archived keys" />
          <Switch label="Compact rows" />
        </div>
      </Popover.Content>
    </Popover>
  );
}
export function Wrong() {
  return (
    <RenameKey>
      <Input label="Name" defaultValue="support-bot" error="Another key has this name." />
    </RenameKey>
  );
}
export function Busy() {
  return (
    <RenameKey busy>
      <Input label="Name" defaultValue="checkout-web" readOnly />
    </RenameKey>
  );
}
export function Long() {
  return (
    <Popover inline trapFocus>
      <Popover.Content
        title="Keys that may use this model"
        width="sm"
        className="max-h-320"
        footer={
          <Button size="sm" variant="primary">
            Save
          </Button>
        }
      >
        <div className="flex flex-col gap-16">
          {keys.map((k) => (
            <Switch key={k.id} label={k.name} defaultChecked />
          ))}
        </div>
      </Popover.Content>
    </Popover>
  );
}
export function States() {
  return (
    <>
      <StateSection title="Open beside its button: a form, and settings">
        <div className="h-240">
          <Popover open trapFocus>
            <Popover.Trigger>
              <Button data-force="open">Rename</Button>
            </Popover.Trigger>
            <Popover.Content title="Rename key" width="sm" footer={<Button size="sm">Cancel</Button>}>
              <Input label="Name" defaultValue="checkout-web" />
            </Popover.Content>
          </Popover>
        </div>
        <div className="h-200">
          <Popover open>
            <Popover.Trigger>
              <Button data-force="open">Display options</Button>
            </Popover.Trigger>
            <Popover.Content title="Display options" width="sm">
              <Switch label="Show archived keys" />
            </Popover.Content>
          </Popover>
        </div>
      </StateSection>
      <StateSection title="More than fits">
        <Long />
      </StateSection>
    </>
  );
}
