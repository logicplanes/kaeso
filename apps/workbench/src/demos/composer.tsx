import { useEffect, useRef, useState } from "react";
import { Button, icons } from "@logicplanes/kaeso-ui";
import { Composer, type Attachment } from "@logicplanes/kaeso-ui/playground";
import { prompts } from "~/fixtures/playground";
import { StateSection } from "~/lib/states";

const receipt: Attachment = { id: "receipt", name: "receipt-northwind.svg", type: "image/svg+xml", src: "/demos/receipt.svg" };
const invoice: Attachment = { id: "invoice", name: "invoice-2026-10.pdf", type: "application/pdf" };
const files: Attachment[] = [
  receipt,
  invoice,
  { id: "screen", name: "settings-screen.svg", type: "image/svg+xml", src: "/demos/screenshot.svg" },
  { id: "standup", name: "standup-notes.m4a", type: "audio/mp4" },
];
const takes = { onAttach: () => undefined, onRemoveAttachment: () => undefined };

export const meta = {
  title: "Composer",
  description: "Where one writes to a model: the prompt, the files that go with it, and the button that sends it or stops the answer.",
  group: "Requests and routes",
  entry: "playground",
  import: "Composer",
  barrel: false,
  keyboard: [
    ["Enter", 'Sends; while a response arrives it says how to send instead (with submitOn="mod-enter", adds a line)'],
    ["Shift Enter", "Adds a line"],
    ["⌘ Enter", "Sends (Ctrl Enter on Windows and Linux)"],
  ],
  a11y: [
    "The text box is named by aria-label (“Prompt” by default) and announces its shortcuts through aria-keyshortcuts; Send and Stop are icon buttons named by their labels, which their tooltips show.",
    "Enter never sends while an input method is composing (Chinese, Japanese, Korean): the Enter that picks a candidate stays the input method's.",
    "On a touch screen Enter adds a line and the Send button sends, as in the messaging apps there; elsewhere the on-screen keyboard's Enter key reads Send (enterkeyhint).",
    "Send and Stop are one button that keeps its place and width, so the focus stays on it when a response starts or ends.",
    "Send can be reached while there is nothing to send, and says why it waits.",
    "While a response arrives, the text box's description says to stop it to send the next prompt; Enter shows that beside Stop.",
    "A click anywhere in the box, the button row included, puts the cursor in the text box.",
    "Attach files is a button in the row, so files reach the prompt without dragging; dropping and pasting are shortcuts for it, and a status message names what was added.",
    "Each waiting file has a remove button named after it. Pressed by keyboard, it hands the focus to the next file's, and after the last one to the text box.",
  ],
  instead: [
    { when: "Text that is saved, not sent", use: "textarea" },
    { when: "What the model answered", use: "response-view" },
    { when: "Choosing the model that answers", use: "model-picker" },
  ],
};
export const examples = [{ id: "ask", title: "A prompt with its files", fn: "Ask", minHeight: 280 }];
export const kinds = [
  { name: "One line to start", says: "under a conversation, which needs the room", fn: "Small" },
  { name: "Two lines to start", says: "where writing the prompt comes first", fn: "Medium" },
  { name: "With controls", says: "for what belongs to the next prompt, such as its parameters", fn: "WithControls" },
  { name: "For long texts", says: "where Enter adds a line and ⌘ Enter sends", fn: "ModEnter" },
  { name: "With files", says: "for models that read pictures, documents or sound", fn: "WithFiles", wide: true },
];
export const conditions = [
  { name: "A response arrives", fn: "Streaming" },
  { name: "Being sent", fn: "Sending" },
  { name: "Files over it", fn: "Over" },
  { name: "Off", fn: "Off" },
  { name: "Longer than it grows", fn: "Long", wide: true },
];

/** Keeps the files a person picks, drops or pastes until they are sent. */
function useFiles(first: Attachment[]) {
  const [attachments, setAttachments] = useState(first);
  return {
    attachments,
    onAttach: (picked: File[]) =>
      setAttachments((now) => [
        ...now,
        ...picked.map((f) => ({
          id: crypto.randomUUID(),
          name: f.name,
          type: f.type,
          ...(f.type.startsWith("image/") ? { src: URL.createObjectURL(f) } : {}),
        })),
      ]),
    onRemoveAttachment: (id: string) => setAttachments((now) => now.filter((a) => a.id !== id)),
    clear: () => setAttachments([]),
  };
}
export function Ask() {
  const { clear, ...waiting } = useFiles([receipt, invoice]);
  const [streaming, setStreaming] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  return (
    <Composer
      {...waiting}
      className="w-full max-w-640"
      defaultValue="What did we pay Northwind in October?"
      accept="image/*,application/pdf"
      streaming={streaming}
      onSubmit={() => {
        clear();
        setStreaming(true);
        timer.current = setTimeout(() => setStreaming(false), 2400);
      }}
      onStop={() => {
        clearTimeout(timer.current);
        setStreaming(false);
      }}
      actions={<Button size="sm" variant="ghost" icon={icons.displayOptions} aria-label="Parameters" />}
    />
  );
}
export function Small() {
  return <Composer size="sm" className="w-full" placeholder="Ask a follow-up" />;
}
export function Medium() {
  return <Composer className="w-full" />;
}
export function WithControls() {
  return (
    <Composer
      size="sm"
      className="w-full"
      aria-label="Message all models"
      placeholder="Message 3 models"
      actions={
        <>
          <Button size="sm" variant="ghost" icon={icons.displayOptions} aria-label="Parameters" />
          <Button size="sm" variant="ghost" leadingIcon={icons.list}>
            Questions
          </Button>
        </>
      }
    />
  );
}
export function ModEnter() {
  return <Composer size="sm" className="w-full" submitOn="mod-enter" placeholder="Write the system prompt" />;
}
export function WithFiles() {
  const { clear, ...waiting } = useFiles(files);
  return <Composer {...waiting} size="sm" className="w-full" placeholder="Ask about the files" onSubmit={clear} />;
}
export function Streaming() {
  return <Composer streaming size="sm" className="w-full" defaultValue={prompts[1]} />;
}
export function Sending() {
  return <Composer loading size="sm" className="w-full" defaultValue={prompts[1]} />;
}
export function Over() {
  return <Composer {...takes} data-force="drop" size="sm" className="w-full" attachLabel="Attach images or PDFs" />;
}
export function Off() {
  return <Composer disabled disabledReason="Choose a model to write a prompt" size="sm" className="w-full" />;
}
export function Long() {
  return <Composer size="sm" className="w-full" maxRows={6} defaultValue={manyLines} />;
}
const manyLines = Array.from({ length: 14 }, (_, i) => `${i + 1}. ${prompts[0]}`).join("\n");

export function States() {
  const parameters = (force?: string) => (
    <Button size="sm" variant="ghost" icon={icons.displayOptions} aria-label="Parameters" {...(force ? { "data-force": force } : {})} />
  );
  return (
    <div className="flex w-640 flex-col">
      <StateSection title="Empty">
        <Composer />
      </StateSection>
      <StateSection title="Written">
        <Composer defaultValue={prompts[0]} />
      </StateSection>
      <StateSection title="Hover">
        <Composer data-force="hover" defaultValue={prompts[1]} />
      </StateSection>
      <StateSection title="Focus, by keyboard or click">
        <Composer data-force="focus" defaultValue={prompts[1]} />
      </StateSection>
      <StateSection title="Ten lines, then it scrolls with a fade">
        <Composer defaultValue={manyLines} />
      </StateSection>
      <StateSection title="Sending">
        <Composer loading defaultValue={prompts[0]} />
      </StateSection>
      <StateSection title="Streaming: Stop">
        <Composer streaming defaultValue="" placeholder="Message 3 models" />
      </StateSection>
      <StateSection title="Streaming, the next prompt written">
        <Composer streaming defaultValue={prompts[1]} placeholder="Message 3 models" />
      </StateSection>
      <StateSection title="One line to start (sm)">
        <Composer size="sm" placeholder="Ask a follow-up" />
      </StateSection>
      <StateSection title="sm, grown to three lines">
        <Composer size="sm" defaultValue={`${prompts[0]}\n${prompts[1]}`} />
      </StateSection>
      <StateSection title="Send with ⌘ Enter">
        <Composer submitOn="mod-enter" defaultValue="You write support replies for Northwind." />
      </StateSection>
      <StateSection title="Disabled">
        <Composer disabled disabledReason="Choose a model to write a prompt" />
      </StateSection>
      <StateSection title="Disabled, with a prompt">
        <Composer disabled defaultValue={prompts[0]} />
      </StateSection>
      <StateSection title="With controls">
        <WithControls />
      </StateSection>
      <StateSection title="With attachments">
        <Composer attachments={[receipt, invoice]} defaultValue="What did we pay Northwind in October?" {...takes} />
      </StateSection>
      <StateSection title="More files than two rows hold">
        <Composer size="sm" {...takes} attachments={Array.from({ length: 4 }, (_, n) => files.map((f) => ({ ...f, id: `${f.id}-${n}` }))).flat()} />
      </StateSection>
      <StateSection title="A long name, and an image that can't load">
        <Composer
          size="sm"
          {...takes}
          attachments={[
            { id: "long", name: "quarterly-provider-spend-by-project-2026-q3-final-reviewed.pdf", type: "application/pdf" },
            { id: "broken", name: "receipt-northwind.png", type: "image/png", src: "data:image/png;base64,AAAA" },
          ]}
        />
      </StateSection>
      <StateSection title="Files over it">
        <Composer data-force="drop" attachments={[receipt]} {...takes} />
      </StateSection>
      <StateSection title="Disabled, with attachments">
        <Composer disabled attachments={[receipt, invoice]} {...takes} />
      </StateSection>
      <StateSection title="Button row controls on the composer">
        <div className="flex flex-col gap-12">
          {[
            ["rest", undefined],
            ["hover", "hover"],
            ["pressed", "pressed"],
          ].map(([id, force]) => (
            <div key={id} data-cell={`controls-${id}`}>
              <Composer streaming defaultValue="" placeholder="Message 3 models" actions={parameters(force)} />
            </div>
          ))}
        </div>
      </StateSection>
    </div>
  );
}
