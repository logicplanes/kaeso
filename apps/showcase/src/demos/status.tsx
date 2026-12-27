import { List, Section, SettingsGroup, SettingsRow, Status, icons } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Status",
  description: "Says how something is doing right now, in one word: up, signed out, failed.",
  group: "Small marks",
  entry: "status",
  import: "Status",
  a11y: [
    "Its color never says anything its word doesn't.",
    "With a hint it is a stop for the keyboard, and screen readers hear the hint after the word. A finger can't open it: what matters there has to stand elsewhere too.",
  ],
  instead: [
    { when: "A word only some rows have, to set them apart", use: "badge" },
    { when: "News for a whole page", use: "banner" },
    { when: "How much of something is used", use: "meter" },
    { when: "Something that is on or off, and that one can change", use: "switch" },
  ],
};
export const examples = [
  { id: "list", title: "In a list", fn: "InAList" },
  {
    id: "alone",
    title: "On its own",
    fn: "OnItsOwn",
    description:
      "Where somebody comes to ask whether it works, good is green. In a list, where most rows are fine, good is grey, so what needs a look stands out.",
  },
];
export const kinds = [
  { name: "Neutral", says: "for what is as it should be, or off on purpose", fn: "Neutral" },
  { name: "Info", says: "for what is under way", fn: "Info" },
  { name: "Success", says: "for what is up or has worked, where somebody asks", fn: "Success" },
  { name: "Warning", says: "for what to look at soon", fn: "Warning" },
  { name: "Danger", says: "for what failed, or is down", fn: "Danger" },
  { name: "With a mark", says: "where it is the answer to the whole page", fn: "WithAMark" },
];
export const conditions = [
  { name: "With a reason, under the pointer or by keyboard", fn: "WithHint" },
  { name: "Too long for its place", fn: "TooLong" },
];
export function InAList() {
  return (
    <div className="w-full">
      <List
        aria-label="MCP servers"
        items={[
          { id: "calendar", title: "Calendar", subtitle: "calendar.example.com", meta: <Status size="sm">Connected</Status>, date: "12 tools" },
          { id: "issues", title: "Issue tracker", subtitle: "issues.example.com", meta: <Status size="sm">Connected</Status>, date: "21 tools" },
          {
            id: "mail",
            title: "Mail",
            subtitle: "mail.example.com",
            meta: (
              <Status size="sm" tone="warning">
                Signed out
              </Status>
            ),
            date: "6 tools",
          },
          {
            id: "search",
            title: "Search",
            subtitle: "search.example.com",
            meta: (
              <Status size="sm" tone="danger">
                Unreachable
              </Status>
            ),
            date: "2 tools",
          },
        ]}
      />
    </div>
  );
}
export function OnItsOwn() {
  return (
    <div className="w-full">
      <Section spacing="settings" title="Services">
        <SettingsGroup>
          <SettingsRow title="PostgreSQL" description="Users, organizations, keys, settings and usage." control={<Status tone="success">Up</Status>} />
          <SettingsRow title="ClickHouse" description="Request logs." control={<Status tone="danger">Down</Status>} />
          <SettingsRow title="Valkey" description="Limits and caches." control={<Status tone="success">Up</Status>} />
        </SettingsGroup>
      </Section>
    </div>
  );
}
export function Neutral() {
  return <Status>Connected</Status>;
}
export function Info() {
  return <Status tone="info">Updating</Status>;
}
export function Success() {
  return <Status tone="success">Up</Status>;
}
export function Warning() {
  return <Status tone="warning">Signed out</Status>;
}
export function Danger() {
  return <Status tone="danger">Down</Status>;
}
export function WithAMark() {
  return (
    <Status tone="success" icon={icons.success}>
      Up to date
    </Status>
  );
}
export function WithHint() {
  return (
    <Status tone="danger" hint="The server refused the connection.">
      Unreachable
    </Status>
  );
}
export function TooLong() {
  return (
    <div className="flex w-160">
      <Status>Connected as ada.okafor@example.com</Status>
    </div>
  );
}
const TONES = ["neutral", "info", "success", "warning", "danger"] as const;
const WORD = { neutral: "Connected", info: "Updating", success: "Up", warning: "Signed out", danger: "Down" };
const SURFACES = [
  { label: "Panel", className: "bg-panel" },
  { label: "Row hover", className: "bg-fill-1" },
  { label: "Selected row", className: "bg-fill-2" },
  { label: "Card", className: "bg-raised shadow-xs" },
];
export function States() {
  return (
    <>
      <StateSection title="Every tone in both sizes, on every surface a status sits on">
        <div className="flex flex-col gap-8">
          {SURFACES.map((surface) => (
            <div key={surface.label} className="flex flex-col gap-4">
              <span className="text-caption font-medium text-fg-secondary">{surface.label}</span>
              <div className={`flex min-h-44 flex-wrap items-center gap-16 rounded-item px-12 ${surface.className}`}>
                {(["md", "sm"] as const).map((size) =>
                  TONES.map((tone) => (
                    <Status key={size + tone} tone={tone} size={size}>
                      {WORD[tone]}
                    </Status>
                  )),
                )}
              </div>
            </div>
          ))}
        </div>
      </StateSection>
      <StateSection title="With a mark in both sizes, and too long for its place">
        <div className="flex flex-wrap items-center gap-24">
          <WithAMark />
          <Status tone="success" size="sm" icon={icons.success}>
            Up to date
          </Status>
          <TooLong />
        </div>
      </StateSection>
    </>
  );
}
