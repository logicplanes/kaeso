import { Banner, Input, KeyValue, Link, Table, Text } from "@logicplanes/kaeso-ui";
import { Markdown } from "@logicplanes/kaeso-ui/markdown";
import { Matrix, StateSection } from "~/lib/states";

export const meta = {
  title: "Link",
  description: "Words that lead somewhere: to another page of the app, to its documentation, or to a place further down.",
  group: "Buttons and links",
  entry: "link",
  import: "Link",
  keyboard: [["Enter", "Follows the link"]],
  a11y: [
    "In text the underline says that words are a link, so it is always there: color alone never says it. In a list, a table or a foot the place says it, and the line comes with the pointer.",
    'An outside address opens in a new tab, with rel="noopener noreferrer", and says so to screen readers. Whoever copies the words gets the words alone.',
    "Router links come from LinkProvider.",
  ],
  instead: [
    { when: "Something happens here instead of leading away: a button that looks like a link", use: "button" },
    { when: "Rows that each open one thing", use: "list" },
    { when: "The pages of an app", use: "sidebar" },
    { when: "The headings of a long page", use: "table-of-contents" },
  ],
};
export const examples = [
  { id: "sentence", title: "In a notice", fn: "InANotice" },
  { id: "facts", title: "Beside facts", fn: "InFacts" },
  {
    id: "outside",
    title: "In a text that only links outside",
    fn: "ReleaseNotes",
    description: "An arrow after each of them would say nothing, so it is left out. Markdown does so by itself.",
  },
];
export const kinds = [
  { name: "In a sentence", says: "in its color, always underlined", fn: "Inline" },
  { name: "On a line of its own", says: "under a form or beside a button, easy to hit with a finger", fn: "Action" },
  { name: "Quiet", says: "in a foot or beside facts, where it isn't what one came for", fn: "Quiet" },
  { name: "A name", says: "in a list or a table, underlined when one points at it", fn: "Name" },
  { name: "A heading", says: "leads to itself, so that one can pass on its address", fn: "HeadingLink" },
  { name: "A page to read next", says: "with a sentence about it", fn: "Cards", wide: true },
];
export const conditions = [
  { name: "Opens a new tab", fn: "External" },
  { name: "Longer than its place", fn: "TooLong" },
];

export function InANotice() {
  return (
    <div className="w-480 max-w-full">
      <Banner tone="neutral" title="This install doesn't send email">
        Nobody hears of an invitation by itself; copy its link and pass it on. <Link href="https://docs.kaeso.app/self-hosting/email">Set up SMTP</Link>
      </Banner>
    </div>
  );
}
export function InFacts() {
  return (
    <div className="w-400 max-w-full">
      <KeyValue
        items={[
          { label: "Model", value: <Link href="#facts">Claude Haiku 5.5</Link> },
          { label: "Provider", value: "Anthropic" },
          { label: "Key", value: <Link href="#facts">checkout-web</Link> },
          { label: "Member", value: <Link href="#facts">Ada Okafor</Link> },
        ]}
      />
    </div>
  );
}
export function ReleaseNotes() {
  return (
    <div className="w-480 max-w-full">
      <Markdown
        text={[
          "- A link in a section's actions keeps its words on one line ([#1460](https://github.com/logicplanes/kaeso/pull/1460))",
          "- Links in a paragraph no longer overlap each other's touch areas ([#661](https://github.com/logicplanes/kaeso/pull/661))",
        ].join("\n")}
      />
    </div>
  );
}
export function Inline() {
  return (
    <Text tone="secondary" className="w-240">
      Apps send a key with every request. <Link href="#kinds">Read how keys work</Link> before you pass one on.
    </Text>
  );
}
export function Action() {
  return (
    <div className="flex w-240 flex-col gap-12">
      <Input type="password" label="Password" />
      <Link href="#kinds" variant="action">
        Forgot your password?
      </Link>
    </div>
  );
}
export function Quiet() {
  return (
    <div className="flex gap-20">
      <Link href="#kinds" variant="quiet">
        Legal notice
      </Link>
      <Link href="https://github.com/logicplanes/kaeso" variant="quiet">
        Source code
      </Link>
    </div>
  );
}
export function Name() {
  return (
    <Table aria-label="Projects" className="w-240">
      <Table.Body>
        {Object.entries({ "Checkout assistant": "29,759", "Search ranking": "14,088", "Support triage": "3,607" }).map(([name, requests]) => (
          <Table.Row key={name}>
            <Table.Cell>
              <Link href="#kinds" variant="standalone">
                {name}
              </Link>
            </Table.Cell>
            <Table.Cell align="end">{requests}</Table.Cell>
          </Table.Row>
        ))}
      </Table.Body>
    </Table>
  );
}
export function HeadingLink() {
  return (
    <h3 id="create-a-key" className="text-title-sm font-semibold text-fg">
      <Link href="#create-a-key" variant="heading" data-force="hover">
        Create a key
      </Link>
    </h3>
  );
}
export function Cards() {
  return (
    <ul className="grid w-full max-w-640 gap-12 sm:grid-cols-2">
      <li className="flex">
        <Link href="#kinds" variant="card" className="w-full">
          <span>Calling models</span>
          <Text variant="small" tone="secondary">
            Call models from your app with the OpenAI and Anthropic SDKs.
          </Text>
        </Link>
      </li>
      <li className="flex">
        <Link href="#kinds" variant="card" className="w-full">
          <span>API keys</span>
          <Text variant="small" tone="secondary">
            Limit a key to the models and rates an app needs.
          </Text>
        </Link>
      </li>
    </ul>
  );
}
export function External() {
  return <Link href="https://docs.kaeso.app/console/api-keys">Read about keys</Link>;
}
export function TooLong() {
  return (
    <div className="flex w-200">
      <Link href="#states" className="min-w-0">
        <Text truncate>Answers for customers who write in after closing time</Text>
      </Link>
    </div>
  );
}
const LINK_ROWS = [{ label: "inline" }, { label: "action" }, { label: "quiet" }, { label: "standalone" }, { label: "heading" }, { label: "card" }];

export function States() {
  return (
    <>
      <Matrix
        title="Variants × states"
        rows={LINK_ROWS}
        columns={[
          { label: "Rest", props: {} },
          { label: "Hover", props: { "data-force": "hover" } },
          { label: "Pressed", props: { "data-force": "pressed" } },
          { label: "Focus", props: { "data-force": "focus" } },
        ]}
        render={(r, p) => (
          <Link href="#" variant={r.label as "inline"} {...p}>
            Provider keys
          </Link>
        )}
      />
      <Matrix
        title="External links"
        rows={LINK_ROWS.map((r) => ({ label: `${r.label} external` }))}
        columns={[
          { label: "Rest", props: {} },
          { label: "Hover", props: { "data-force": "hover" } },
          { label: "Pressed", props: { "data-force": "pressed" } },
          { label: "Focus", props: { "data-force": "focus" } },
        ]}
        render={(r, p) => (
          <Link href="https://docs.kaeso.example.com" variant={r.label.split(" ")[0] as "inline"} {...p}>
            Provider keys
          </Link>
        )}
      />
      <StateSection title="In running text, wrapping">
        <div className="flex w-320 flex-col gap-16">
          <p className="text-body text-fg-secondary">
            Applications authenticate with a key. <Link href="https://docs.kaeso.example.com/keys">Read how keys, limits and budgets work together</Link> before
            you create one.
          </p>
          <p className="text-body text-fg-secondary">
            Applications authenticate with a key.{" "}
            <Link href="/keys" data-force="focus">
              Read how keys, limits and budgets work together
            </Link>{" "}
            before you create one.
          </p>
        </div>
      </StateSection>
      <StateSection title="Cards with a description">
        <div className="grid w-560 grid-cols-2 gap-12">
          <Link href="#" variant="card">
            <span className="text-body font-medium">Calling models</span>
            <span className="text-small text-fg-secondary">Call models from your app with the OpenAI and Anthropic SDKs.</span>
          </Link>
          <Link href="https://docs.kaeso.example.com/sdk" variant="card" data-force="hover">
            <span className="text-body font-medium">SDK reference</span>
            <span className="text-small text-fg-secondary">Every request and response field, on the documentation site.</span>
          </Link>
        </div>
      </StateSection>
    </>
  );
}
