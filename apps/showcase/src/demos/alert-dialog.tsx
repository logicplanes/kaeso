import { useEffect, useRef } from "react";
import { AlertDialog, Button, toast } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "AlertDialog",
  description: "Asks before something is lost for good, and says what follows: before a key is deleted, a project archived, a page left without saving.",
  group: "Layers",
  entry: "dialog",
  import: "AlertDialog",
  keyboard: [
    ["Escape", "Cancels"],
    ["Enter", "Presses the button that has the focus; in the field it confirms once the text matches"],
  ],
  a11y: [
    "role=alertdialog. The focus starts on the typed field when there is one; otherwise on the safe answer, or on the confirm for an info confirmation. On a touch screen a field to type in never takes it by itself.",
    "The confirm names the verb and object (“Delete key”).",
    "While the text doesn't match, the confirm says what to type, and Enter in the field says it under the field and reads it out.",
    "The Enter that finishes typing in an input method never confirms, and neither does the one that opened the question while it is still held down.",
  ],
  instead: [
    { when: "Something still has to be entered or chosen, such as for how long", use: "dialog" },
    { when: "A list of what goes with it has to be read first", use: "step-dialog" },
    { when: "It can be taken back: do it at once and offer Undo", use: "toast" },
    { when: "Something to know, with nothing to decide", use: "banner" },
  ],
};
export const examples = [
  { id: "typed", title: "Archive a project", fn: "Typed" },
  { id: "delete", title: "Opened by its button", fn: "Delete" },
];
export const kinds = [
  { name: "To delete or stop something", says: "with a red button and the focus on Cancel", fn: "Danger" },
  { name: "Risky, but it can be taken back", says: "with a black button and the focus on Cancel", fn: "Warning" },
  { name: "Harmless", says: "with the focus on the button that does it", fn: "Info", wide: true },
  { name: "Before leaving", says: "where staying is the main answer", fn: "Leave", wide: true },
];
export const conditions = [
  { name: "Sent too early", fn: "TooEarly", wide: true },
  { name: "Working", fn: "Working" },
  { name: "Answers too long for one line", fn: "LongAnswers" },
];

const nothing = () => undefined;
const name = (text: string) => <span className="font-medium text-fg">{text}</span>;
const archive = {
  title: "Archive project?",
  description: <>The keys of {name("Checkout assistant")} stop working at once. This can't be undone; the history stays.</>,
  confirmLabel: "Archive project",
  confirmText: "Checkout assistant",
};

export function Typed() {
  return <AlertDialog inline {...archive} onConfirm={() => void toast("Checkout assistant archived")} />;
}
export function Delete() {
  return (
    <AlertDialog
      trigger={<Button variant="danger-secondary">Delete key</Button>}
      title="Delete provider key?"
      description={<>{name("OpenAI, production")} is the only OpenAI key: requests to it fail until there is another.</>}
      confirmLabel="Delete key"
      onConfirm={() => new Promise((r) => setTimeout(r, 900))}
    />
  );
}
export function Danger() {
  return (
    <AlertDialog
      inline
      title="Delete alias?"
      description={<>Requests that send {name("support-fast")} are refused, unless a model has the same name.</>}
      confirmLabel="Delete alias"
      onConfirm={nothing}
    />
  );
}
export function Warning() {
  return (
    <AlertDialog
      inline
      tone="warning"
      title="Deactivate user?"
      description={<>{name("Jon Weber")} can't sign in, and their keys stop until you reactivate them.</>}
      confirmLabel="Deactivate"
      onConfirm={nothing}
    />
  );
}
export function Info() {
  return (
    <AlertDialog
      inline
      tone="info"
      title="Send the invitation again?"
      description="ana@northwind.example gets a new link; the old one stops working."
      confirmLabel="Send invitation"
      onConfirm={nothing}
    />
  );
}
export function Leave() {
  return (
    <AlertDialog
      inline
      tone="leave"
      title="Leave without saving?"
      description="Your changes to this route are lost; requests keep taking the saved route."
      confirmLabel="Leave"
      cancelLabel="Go back"
      onConfirm={nothing}
    />
  );
}
export function TooEarly() {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    box.current?.querySelector("input")?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
  }, []);
  return <AlertDialog ref={box} inline {...archive} onConfirm={nothing} />;
}
export function Working() {
  return (
    <AlertDialog
      inline
      loading
      tone="warning"
      title="Rotate signing secret?"
      description="The old secret stops at once: the receiver rejects deliveries until it has the new one."
      confirmLabel="Rotate secret"
      onConfirm={nothing}
    />
  );
}
export function LongAnswers() {
  return (
    <AlertDialog
      inline
      tone="leave"
      title="Did you copy the key?"
      description="It is shown only this once; without it you need a new key."
      confirmLabel="Close the window without copying"
      cancelLabel="Go back"
      onConfirm={nothing}
    />
  );
}
export function LongId() {
  return (
    <AlertDialog
      inline
      title="Revoke sk-kso-AbC123dEf456gHi789jKl012mNo345pQr678?"
      description="Applications using it stop authenticating with the gateway at once."
      confirmLabel="Revoke key"
      onConfirm={nothing}
    />
  );
}
export function States() {
  return (
    <StateSection title="Inline">
      <div className="flex flex-col gap-24">
        <Danger />
        <Typed />
        <TooEarly />
        <Working />
        <Info />
        <Leave />
        <LongAnswers />
        <LongId />
      </div>
    </StateSection>
  );
}
