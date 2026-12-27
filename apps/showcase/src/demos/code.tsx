import { Banner, Code, CodeText, Field, Input, KeyValue, Status } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Code",
  description: "A name, a value or a command in the middle of a sentence, written exactly as one types it: a model, a header, a setting.",
  group: "Small marks",
  entry: "code",
  import: "Code",
  a11y: ["Code is a <code> element; screen readers read it as text."],
  instead: [
    { when: "A value that stands alone, such as a tool's name in a list", use: "text" },
    { when: "A value people copy", use: "copy-button" },
    { when: "Several lines, or a command with room of its own", use: "code-block" },
    { when: "A key to press", use: "kbd" },
  ],
};
export const examples = [
  { id: "sentence", title: "In a sentence", fn: "Sentence" },
  {
    id: "message",
    title: "In a message",
    fn: "Message",
    description: "Kaeso's errors and hints write a name between backticks. CodeText shows such a message.",
  },
];
export const kinds = [
  { name: "A name", says: "whole, wherever the line ends", fn: "AName" },
  { name: "A command", says: "broken between its words only", fn: "ACommand" },
  { name: "In a table", says: "where a column is narrow", fn: "InATable" },
];
export const conditions = [
  { name: "In small text", fn: "Small" },
  { name: "Longer than its line", fn: "TooLong" },
  { name: "Where something went wrong", fn: "Wrong" },
];
export function Sentence() {
  return (
    <p className="max-w-prose text-body text-fg-secondary">
      Send requests to <Code>https://ai.example.com/v1</Code> and give a project's key as <Code>Authorization</Code>. The alias <Code>fast</Code> answers with{" "}
      <Code>gpt-5-mini</Code>, and with <Code>claude-haiku-4-5</Code> when that fails.
    </p>
  );
}
export function Message() {
  return (
    <div className="w-full">
      <KeyValue
        items={[
          { label: "Status", value: <Status tone="danger">400 Bad Request</Status> },
          {
            label: "Message",
            value: <CodeText text="The model `gpt-5-mini` doesn't take `top_k`; leave it out, or send the request to `claude-haiku-4-5`." />,
            wrap: true,
          },
        ]}
      />
    </div>
  );
}
export function AName() {
  return (
    <p className="w-240 max-w-full text-body text-fg-secondary">
      Apps that send <Code>claude-haiku-4-5</Code>, <Code>gpt-5-mini</Code> or <Code>gemini-3-flash</Code> keep working.
    </p>
  );
}
export function ACommand() {
  return (
    <p className="w-240 max-w-full text-body text-fg-secondary">
      Run <Code>docker compose exec gateway kaeso-instance setup-link</Code> to print a new link.
    </p>
  );
}
export function Small() {
  return (
    <div className="w-240 max-w-full">
      <Field label="Model id" description={<CodeText text="The id OpenAI uses, sent as `model`." />}>
        <Input size="sm" defaultValue="gpt-5-mini" />
      </Field>
    </div>
  );
}
export function InATable() {
  return (
    <table className="w-240 max-w-full table-fixed text-small text-fg-secondary">
      <tbody>
        {[
          ["Alias", "fast"],
          ["Model", "claude-sonnet-4-5-20250929"],
        ].map(([label, value]) => (
          <tr key={label} className="hairline-b">
            <td className="w-80 py-8 align-top">{label}</td>
            <td className="py-8">
              <Code flow="cell">{value}</Code>
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
export function TooLong() {
  return (
    <p className="w-200 max-w-full text-body text-fg-secondary">
      Add the record <Code>_kaeso-verify.harbor-studio.example.com</Code>, then verify.
    </p>
  );
}
export function Wrong() {
  return (
    <p className="w-240 max-w-full text-small text-danger-text">
      <CodeText text="`203.0.113.300` is not a network; write one such as `203.0.113.0/24`." />
    </p>
  );
}

export function States() {
  return (
    <>
      <StateSection title="In every size of text">
        <div className="flex w-400 max-w-full flex-col gap-12 text-fg-secondary">
          {["text-caption", "text-small", "text-body", "text-body-lg", "text-title-sm text-fg", "text-title text-fg"].map((size) => (
            <p key={size} className={size}>
              Set <Code>KAESO_MASTER_KEY</Code>, then call <Code>POST /v1/responses</Code> with <Code>gpt-5-mini</Code> or <Code>claude-haiku-4-5</Code>.
            </p>
          ))}
        </div>
      </StateSection>
      <StateSection title="Longer than a line, whole, in a table's column">
        <div className="flex w-280 max-w-full flex-col gap-16">
          <ACommand />
          <TooLong />
          <p className="text-body text-fg-secondary">
            Whole: <Code whole>KAESO_MASTER_KEY_PREVIOUS</Code>
          </p>
          <InATable />
        </div>
      </StateSection>
      <StateSection title="On every surface">
        <div className="flex w-400 max-w-full flex-col items-start gap-12 text-small text-fg-secondary">
          {["bg-panel", "bg-raised shadow-xs", "bg-fill-1", "bg-fill-2"].map((ground) => (
            <p key={ground} className={`w-full rounded-group p-12 ${ground}`}>
              <CodeText text="Send `model` with every request." />
            </p>
          ))}
          <Banner title="The key was refused">
            <CodeText text="Send it as `Authorization: Bearer`." />
          </Banner>
          <Wrong />
        </div>
      </StateSection>
    </>
  );
}
