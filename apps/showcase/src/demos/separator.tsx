import { Button, Input, KeyValue, Link, Logo, Separator, Text } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Separator",
  description: "A line where room alone doesn't show that something ends here: over the foot of a page, or between two ways to sign in.",
  group: "Structure",
  entry: "separator",
  import: "Separator",
  a11y: [
    "Read out as a separator, with its direction. Words on the line are read after it as ordinary text.",
    "A quotation's rule and a list item's mark part nothing, so they aren't read out. Add `aria-hidden` to any other line that only decorates.",
    "The line stays visible with forced colors and on paper.",
  ],
  instead: [
    { when: "Parts that have a heading each: room and the heading are enough", use: "section" },
    { when: "Rows under each other, which bring their own lines", use: "list" },
    { when: "Settings that belong together", use: "settings-group" },
    { when: "Groups of actions in a menu", use: "menu" },
  ],
};
export const examples = [{ id: "foot", title: "Over the foot of a page", fn: "Foot" }];
export const kinds = [
  { name: "Faint", says: "between the parts of one thing", fn: "Faint" },
  { name: "Clearer", says: "between two regions of a page", fn: "Clearer" },
  { name: "With words", says: "between two ways to the same place", fn: "Words" },
  { name: "Upright", says: "between two things in a row", fn: "Upright" },
  { name: "In ink", says: "beside a quotation", fn: "Quotation" },
];
export const conditions = [{ name: "Words that need more than a line", fn: "LongWords" }];

export function Foot() {
  return (
    <div className="flex w-400 max-w-full flex-col gap-16">
      <Text variant="title-sm">October spend</Text>
      <KeyValue
        items={[
          { label: "Requests", value: "60,959" },
          { label: "Cost", value: "$184.20" },
        ]}
      />
      <Separator />
      <div className="flex flex-wrap justify-between gap-x-24 gap-y-8">
        <Text variant="small" tone="secondary">
          You can view this page until 12 November.
        </Text>
        <Text variant="small">
          <Link href="#">Made with Kaeso</Link>
        </Text>
      </div>
    </div>
  );
}
export function Faint() {
  return (
    <div className="flex w-240 flex-col gap-12">
      <Text>Is the answer polite?</Text>
      <Separator />
      <Text>Does it name the order?</Text>
    </div>
  );
}
export function Clearer() {
  return (
    <div className="flex w-240 gap-16">
      <div className="flex flex-1 flex-col gap-8">
        <Text>GPT-6.2 Sol</Text>
        <Text tone="secondary">GPT-6.1 Terra</Text>
        <Text tone="secondary">GPT-6 Luna</Text>
      </div>
      <Separator orientation="vertical" tone="default" />
      <div className="flex flex-1 flex-col gap-8">
        <Text>4,812 requests</Text>
        <Text>$41.70</Text>
      </div>
    </div>
  );
}
export function Words() {
  return (
    <div className="flex w-240 flex-col gap-16">
      <Button fullWidth>Continue with SSO</Button>
      <Separator label="or" />
      <Input label="Email" placeholder="ada@northwind.example" />
    </div>
  );
}
export function Upright() {
  return (
    <div className="flex items-center gap-12">
      <Logo.Wordmark size="nav" />
      <Separator orientation="vertical" tone="default" className="h-16 self-center" />
      <Text variant="body-lg">Northwind Labs</Text>
    </div>
  );
}
export function Quotation() {
  return (
    <blockquote className="flex w-240 gap-16">
      <Separator orientation="vertical" tone="ink" />
      <Text tone="secondary">Raise the limit only after the retry loop backs off.</Text>
    </blockquote>
  );
}
export function LongWords() {
  return (
    <div className="w-240">
      <Separator label="or use the account your administrator created for you" />
    </div>
  );
}
export function States() {
  return (
    <StateSection title="Tones, words and orientation">
      <div className="flex w-400 flex-col items-start gap-24">
        <Separator />
        <Separator tone="default" />
        <Separator label="or continue with" />
        <LongWords />
        <div className="w-160">
          <Separator label="oder mit dem Konto Ihrer Organisationsverwaltung" />
        </div>
        <div className="w-160">
          <Separator label="或使用管理员为您创建的账户登录" />
        </div>
        <Clearer />
        <Upright />
        <Quotation />
      </div>
    </StateSection>
  );
}
