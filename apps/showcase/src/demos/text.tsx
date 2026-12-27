import { Avatar, Text, KAESO_TEXT_VARIANTS, type TextVariant, type TextTone } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Text",
  description: "The words and figures of a page: a name, the line under it, a sentence that explains, a title.",
  group: "Text and code",
  entry: "text",
  import: "Text",
  a11y: [
    'Text renders a span by default; pass as="p" for a paragraph and as="h2" for a heading: a size alone makes none.',
    "Cut-off text shows all of itself in a tooltip and is a stop for the keyboard, except inside a button or a link, which is the stop already.",
    "What one has to read is never lighter than secondary; tertiary keeps 4.5:1 on every surface, and is for a dash, never or none.",
  ],
  instead: [
    { when: "The heading of a part of a page, with its actions", use: "section" },
    { when: "A state, such as Active or Failed", use: "status" },
    { when: "A name from code, in the middle of a sentence", use: "code" },
    { when: "Labels with their values, one under the other", use: "key-value" },
    { when: "A big figure one looks for first", use: "dashboard" },
    { when: "What a model wrote, with lists and code", use: "markdown" },
  ],
};
export const examples = [
  { id: "project", title: "A project at a glance", fn: "Project" },
  {
    id: "paragraph",
    title: "A paragraph",
    fn: "Paragraph",
    description: "A heading and the sentence under it. Its lines end without a word alone.",
  },
];
export const kinds = [
  { name: "Body", says: "for names, values and sentences: nearly everything", fn: "Body" },
  { name: "Small", says: "for the second line: who, when, how many", fn: "Small" },
  { name: "Caption", says: "for the label over a column or a chart", fn: "Caption" },
  { name: "Body large", says: "for the heading of a section, in semibold", fn: "BodyLarge" },
  { name: "Title small", says: "for a window, and a page with a bar", fn: "TitleSmall" },
  { name: "Title large", says: "for a settings page, and a page that stands alone", fn: "TitleLarge" },
  { name: "Mono", says: "for what one copies or compares letter by letter", fn: "Mono" },
  { name: "Tabular", says: "for figures under one another", fn: "Tabular" },
  { name: "Colored", says: "for a state, which the words say too", fn: "Colored" },
];
export const conditions = [
  { name: "Too long: all of it on hover and focus", fn: "Truncate" },
  { name: "Nothing there", fn: "Nothing" },
  { name: "A title on two lines", fn: "Balanced" },
];
export function Project() {
  const keys = [
    { name: "checkout-web", by: "Ada Okafor", used: "2 min ago", cost: "$53.96" },
    { name: "checkout-worker", by: "Lin Park", used: "3 h ago", cost: "$6.46" },
    { name: "ci-smoke-tests", by: "Tomás Ruiz", used: "yesterday", cost: "$0.15" },
  ];
  return (
    <div className="flex w-400 flex-col gap-24">
      <div className="flex flex-col gap-4">
        <Text as="h2" variant="title-sm">
          Checkout assistant
        </Text>
        <Text as="p" tone="secondary">
          Answers questions about orders in the web shop.
        </Text>
      </div>
      <div className="flex flex-col gap-16">
        <div className="flex justify-between gap-16">
          <Text variant="caption" tone="secondary">
            Key
          </Text>
          <Text variant="caption" tone="secondary">
            Cost, 30 days
          </Text>
        </div>
        {keys.map((k) => (
          <div key={k.name} className="flex items-center gap-12">
            <Avatar name={k.by} size={24} decorative />
            <div className="flex min-w-0 flex-1 flex-col">
              <Text weight="medium" truncate>
                {k.name}
              </Text>
              <Text variant="small" tone="secondary" truncate>
                {k.by}, {k.used}
              </Text>
            </div>
            <Text tabular>{k.cost}</Text>
          </div>
        ))}
      </div>
    </div>
  );
}
export function Paragraph() {
  return (
    <div className="flex w-400 flex-col gap-8">
      <Text as="h2" variant="body-lg" weight="semibold">
        Keep requests and replies
      </Text>
      <Text as="p" tone="secondary">
        Kaeso keeps what your apps send and what the models answer for 30 days, so that anyone in the project can look into a request that went wrong.
      </Text>
    </div>
  );
}
export function Body() {
  return <Text>Provider key saved</Text>;
}
export function Small() {
  return (
    <Text variant="small" tone="secondary">
      Ada Okafor, 2 min ago
    </Text>
  );
}
export function Caption() {
  return (
    <Text variant="caption" tone="secondary">
      Requests per day
    </Text>
  );
}
export function BodyLarge() {
  return (
    <Text variant="body-lg" weight="semibold">
      Signing in
    </Text>
  );
}
export function TitleSmall() {
  return <Text variant="title-sm">Request logs</Text>;
}
export function TitleLarge() {
  return <Text variant="title-lg">Notifications</Text>;
}
export function Mono() {
  return <Text mono>claude-sonnet-5-5</Text>;
}
export function Tabular() {
  return (
    <div className="flex flex-col items-end">
      <Text tabular>1,204,880</Text>
      <Text tabular>91,117</Text>
      <Text tabular>8,031</Text>
    </div>
  );
}
export function Colored() {
  return (
    <div className="flex flex-col items-center">
      <Text tone="danger">Payment failed</Text>
      <Text tone="warning">Expires in 5 days</Text>
      <Text tone="success">Connected</Text>
    </div>
  );
}
export function Truncate() {
  return (
    <div className="w-200">
      <Text truncate>Checkout assistant, production traffic from the web shop</Text>
    </div>
  );
}
export function Nothing() {
  return <Text tone="tertiary">Never</Text>;
}
export function Balanced() {
  return (
    <div className="w-200">
      <Text as="h3" variant="title-sm">
        Add a provider key to start
      </Text>
    </div>
  );
}
const SIZES = Object.keys(KAESO_TEXT_VARIANTS.variant) as TextVariant[];
const TONES: [TextTone, string][] = [
  ["default", "Provider key saved"],
  ["secondary", "Last used 2 min ago"],
  ["tertiary", "Never"],
  ["danger", "Unreachable"],
  ["success", "Connected"],
  ["warning", "Expires in 5 days"],
  ["info", "Syncing models"],
];
const SURFACES = [
  { label: "Panel", className: "bg-panel" },
  { label: "Side", className: "bg-side" },
  { label: "Card", className: "bg-raised shadow-xs" },
  { label: "Chosen row", className: "bg-fill-2" },
];
export function States() {
  return (
    <>
      <StateSection title="Scale">
        <div className="flex w-640 flex-col gap-8">
          {SIZES.map((v) => (
            <Text key={v} variant={v}>
              {v === "metric" ? "$1,284.20" : `${v}: Route each request to the model you choose`}
            </Text>
          ))}
        </div>
      </StateSection>
      <StateSection title="Tones on every surface">
        <div className="flex flex-wrap gap-8">
          {SURFACES.map((s) => (
            <div key={s.label} className={`flex w-160 flex-col gap-6 rounded-group p-16 ${s.className}`}>
              <Text variant="caption" tone="secondary">
                {s.label}
              </Text>
              {TONES.map(([t, words]) => (
                <Text key={t} tone={t}>
                  {words}
                </Text>
              ))}
            </div>
          ))}
        </div>
      </StateSection>
      <StateSection title="Too long: at rest, by keyboard, and made of parts">
        <div className="flex flex-col gap-16">
          <Truncate />
          <div className="w-240">
            <Text truncate data-force="focus">
              Northwind Labs Research and Development, production traffic
            </Text>
          </div>
          <div className="w-240">
            <Text variant="small" tone="secondary" truncate>
              {"Set by "}
              <Text variant="small" weight="medium">
                Ada Okafor
              </Text>
              {" for every project of Northwind Labs"}
            </Text>
          </div>
        </div>
      </StateSection>
      <StateSection title="Titles that wrap, in German and Chinese too">
        <div className="flex flex-wrap gap-24">
          {["Send the first request of this project", "Einmalanmeldung für Süddeutschland einrichten", "为这个项目添加第一个提供商密钥以开始使用"].map(
            (words) => (
              <Text key={words} as="h3" variant="title-sm" className="block w-200">
                {words}
              </Text>
            ),
          )}
        </div>
      </StateSection>
    </>
  );
}
