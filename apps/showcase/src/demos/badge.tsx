import { Badge, List, Status, Tag, Text } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Badge",
  description: "A word beside a name that sets it apart from its neighbours: what kind it is, or what to look at.",
  group: "Small marks",
  entry: "badge",
  import: "Badge",
  a11y: [
    "Its color never says anything its word doesn't.",
    "With a hint it is a stop for the keyboard, and screen readers hear the hint after the word. A finger can't open it: what matters there has to stand elsewhere too.",
  ],
  instead: [
    { when: "The state every row has, in a column of its own", use: "status" },
    { when: "A figure, such as how many or which version", use: "text" },
    { when: "Something one can press or take away", use: "tag" },
    { when: "A name or an id from code", use: "code" },
    { when: "News for a whole page", use: "banner" },
  ],
};
export const examples = [
  { id: "list", title: "In a list", fn: "InAList" },
  { id: "tools", title: "Beside a figure", fn: "BesideAFigure", description: "What kind a tool is stands in a badge, how often it was called is text." },
];
export const kinds = [
  { name: "Neutral", says: "for what kind it is, or whose", fn: "Neutral" },
  { name: "Info", says: "for news: something new, planned or running", fn: "Info" },
  { name: "Success", says: "for what worked, where that could have gone otherwise", fn: "Success" },
  { name: "Warning", says: "for what to look at soon", fn: "Warning" },
  { name: "Danger", says: "for what failed, or is gone", fn: "Danger" },
];
export const conditions = [
  { name: "With a reason, under the pointer or by keyboard", fn: "WithHint" },
  { name: "Too long for its place", fn: "TooLong" },
];
export function InAList() {
  return (
    <div className="w-full">
      <List
        aria-label="API keys"
        items={[
          { id: "web", title: "checkout-web", date: "2 min ago" },
          {
            id: "nightly",
            title: "ci-nightly",
            meta: (
              <Badge tone="warning" hint="Stops working on 1 November">
                Expires soon
              </Badge>
            ),
            date: "3 h ago",
          },
          { id: "bot", title: "support-bot", meta: <Badge>Service account</Badge>, date: "Yesterday" },
          { id: "old", title: "checkout-old", meta: <Badge tone="danger">Revoked</Badge>, date: "4 Aug" },
        ]}
      />
    </div>
  );
}
export function BesideAFigure() {
  const calls = (count: string) => (
    <Text variant="small" tone="secondary" tabular>
      {count}
    </Text>
  );
  return (
    <div className="w-full">
      <List
        aria-label="Tools"
        items={[
          {
            id: "search",
            title: <Text mono>social__search_posts</Text>,
            textValue: "social__search_posts",
            meta: <Badge>Read-only</Badge>,
            date: calls("1,204 calls"),
          },
          {
            id: "create",
            title: <Text mono>social__create_post</Text>,
            textValue: "social__create_post",
            meta: <Badge tone="warning">Destructive</Badge>,
            date: calls("38 calls"),
          },
        ]}
      />
    </div>
  );
}
export function Neutral() {
  return <Badge>Custom</Badge>;
}
export function Info() {
  return <Badge tone="info">Update available</Badge>;
}
export function Success() {
  return <Badge tone="success">Verified</Badge>;
}
export function Warning() {
  return <Badge tone="warning">Expires soon</Badge>;
}
export function Danger() {
  return <Badge tone="danger">Revoked</Badge>;
}
export function WithHint() {
  return <Badge hint="Refuses requests once it is used up.">Hard</Badge>;
}
export function TooLong() {
  return (
    <div className="flex w-160">
      <Badge>Checkout assistant · Developer</Badge>
    </div>
  );
}
const TONES = ["neutral", "success", "warning", "danger", "info", "outline", "ink"] as const;
const WORD = { neutral: "Inference", success: "Active", warning: "Expiring", danger: "Failed", info: "Syncing", outline: "Platform", ink: "New" };
const SURFACES = [
  { label: "Panel", className: "bg-panel" },
  { label: "Row hover", className: "bg-fill-1 controls-on-fill" },
  { label: "Selected row", className: "bg-fill-2 controls-on-fill" },
  { label: "Card", className: "bg-raised shadow-xs" },
  { label: "Selected in a card", className: "bg-raised-pressed controls-on-fill" },
];
export function States() {
  return (
    <>
      <StateSection title="Every tone on every surface a badge sits on">
        <div className="flex flex-col gap-8">
          {SURFACES.map((surface) => (
            <div key={surface.label} className="flex flex-col gap-4">
              <span className="text-caption font-medium text-fg-tertiary">{surface.label}</span>
              <div className={`flex h-44 items-center gap-8 rounded-item px-12 ${surface.className}`}>
                {TONES.map((t) => (
                  <Badge key={t} tone={t}>
                    {WORD[t]}
                  </Badge>
                ))}
              </div>
            </div>
          ))}
        </div>
      </StateSection>
      <StateSection title="Beside a tag and a status, a long label in a narrow column, and one with a reason, at rest and focused">
        <div className="flex flex-col gap-12">
          <div className="flex items-center gap-8">
            <Badge>Owner</Badge>
            <Tag size="sm">gpt-5</Tag>
            <Status tone="success">Healthy</Status>
          </div>
          <div className="flex w-120">
            <Badge>Platform administrator</Badge>
          </div>
          <div className="flex items-center gap-8">
            <Badge hint="Refuses requests once it is used up.">Hard</Badge>
            <Badge hint="Refuses requests once it is used up." data-force="focus">
              Hard
            </Badge>
          </div>
        </div>
      </StateSection>
    </>
  );
}
