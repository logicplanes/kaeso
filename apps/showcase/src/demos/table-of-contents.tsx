import { Section, TableOfContents } from "@logicplanes/kaeso-ui";
import { StateSection, forceIn } from "~/lib/states";

export const meta = {
  title: "TableOfContents",
  description: "The headings of a long page beside its text: they show what is on it, lead there with one press and mark the part one is reading.",
  group: "Frame",
  entry: "toc",
  import: "TableOfContents",
  a11y: [
    "A navigation landmark named by its title; the heading being read has aria-current=location.",
    "Every heading is a link, 44px high with a coarse pointer.",
    "Folded, its title is a button that says whether the list is open.",
  ],
  instead: [
    { when: "The pages of a site or an app", use: "sidebar" },
    { when: "Parts of a page of which one shows at a time", use: "tabs" },
    { when: "Details that most readers can skip", use: "collapsible" },
  ],
};
export const examples = [{ id: "basic", title: "Beside a page", fn: "Basic" }];
const page = [
  {
    id: "running-requests",
    label: "What a running request holds",
    text: [
      "Each running request holds what it can cost at most, at the prices the project pays for the model: its input, estimated from its size, and its output limit.",
      "While requests still running could use up a hard budget, Kaeso refuses the next one and says when to try again.",
      "To run more requests side by side under a small budget, send a lower output limit.",
    ],
  },
  {
    id: "features-without-a-price",
    label: "Features without a price",
    text: [
      "Some features bill per call, at a price Kaeso doesn't know. While a spend budget applies, it refuses a request that uses one, before it reaches the provider.",
    ],
  },
  {
    id: "web-searches",
    label: "Web searches",
    depth: 1 as const,
    text: ["A web search passes when the model has a price per search and the request caps its searches."],
  },
  {
    id: "long-context",
    label: "Long context",
    depth: 1 as const,
    text: ["A model with prices for long prompts holds its input at the highest of them."],
  },
  {
    id: "after-the-reply",
    label: "After the reply",
    text: [
      "Once the provider has reported what it billed, the budget counts that, and what the request held is free again.",
      "A stream holds its share for as long as it runs. A video holds it until it is billed or has failed.",
    ],
  },
];
export function Basic() {
  return (
    <div className="h-360 w-full max-w-720 overflow-y-auto">
      <div className="flex flex-col gap-32 p-8 sm:flex-row sm:gap-48">
        <div className="order-last flex min-w-0 flex-1 flex-col gap-32 sm:order-first">
          {page.map(({ id, label, text }) => (
            <div key={id} id={id}>
              <Section title={label} spacing="none">
                <div className="flex flex-col gap-12">
                  {text.map((sentence) => (
                    <p key={sentence} className="text-body text-fg-secondary">
                      {sentence}
                    </p>
                  ))}
                </div>
              </Section>
            </div>
          ))}
        </div>
        <div className="shrink-0 sm:w-200">
          <TableOfContents items={page} className="sm:sticky sm:top-8" />
        </div>
      </div>
    </div>
  );
}
export const kinds = [
  { name: "Beside the text", says: "where the page has room for it", fn: "Beside" },
  { name: "Folded under its title", says: "at the top of the page on a phone or a tablet", fn: "Folded" },
];
export const conditions = [
  { name: "Taller than the window", fn: "Tall" },
  { name: "Long headings", fn: "LongHeadings" },
];
const items = [
  { id: "add-a-limit", label: "Add a limit" },
  { id: "budgets", label: "Budgets" },
  { id: "spend", label: "Spend", depth: 1 as const },
  { id: "tokens", label: "Tokens", depth: 1 as const },
  { id: "rates", label: "Rates" },
  { id: "refused-requests", label: "Refused requests" },
];
export function Beside() {
  return <TableOfContents items={items} active="spend" className="w-200" />;
}
export function Folded() {
  return <TableOfContents items={items} collapsible className="w-320 max-w-full" />;
}
const settings = ["Listening", "Browser apps", "Databases", "Master keys", "Email", "Sign-in", "Legal pages", "Search engines", "Updates", "Webhooks"];
export function Tall() {
  return (
    <div className="flex h-240">
      <TableOfContents items={settings.map((label) => ({ id: label.toLowerCase().replace(" ", "-"), label }))} active="email" className="w-200" />
    </div>
  );
}
export function LongHeadings() {
  return (
    <TableOfContents
      items={[
        { id: "reads", label: "How the gateway reads its settings" },
        { id: "keys", label: "Stored secrets are encrypted with master keys that are not configured" },
        { id: "next", label: "Next steps" },
      ]}
      active="keys"
      className="w-200"
    />
  );
}
export function States() {
  return (
    <>
      <StateSection title="Hover, pressed and focus">
        <div className="flex gap-32">
          <div ref={forceIn('a[href="#budgets"]', "hover")}>
            <Beside />
          </div>
          <div ref={forceIn('a[href="#budgets"]', "pressed")}>
            <Beside />
          </div>
          <div ref={forceIn('a[href="#rates"]', "focus")}>
            <Beside />
          </div>
        </div>
      </StateSection>
      <StateSection title="The heading being read, under the pointer and with focus">
        <div className="flex gap-32">
          <div ref={forceIn('a[href="#spend"]', "hover")}>
            <Beside />
          </div>
          <div ref={forceIn('a[href="#spend"]', "focus")}>
            <Beside />
          </div>
        </div>
      </StateSection>
      <StateSection title="Long headings, and right to left">
        <div className="flex gap-32">
          <LongHeadings />
          <div dir="rtl">
            <Beside />
          </div>
        </div>
      </StateSection>
      <StateSection title="Taller than its room, and folded">
        <div className="flex gap-32">
          <Tall />
          <Folded />
        </div>
      </StateSection>
    </>
  );
}
