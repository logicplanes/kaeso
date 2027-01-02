import {
  Avatar,
  Badge,
  Button,
  InsetContent,
  KeyValue,
  List,
  Section,
  SettingsGroup,
  SettingsRow,
  SplitView,
  Switch,
  TableOfContents,
  icons,
} from "@logicplanes/kaeso-ui";
import { members } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Section",
  description: "A heading with what belongs to it: the parts of a page of settings, of a sheet or of a document.",
  group: "Rows and tables",
  entry: "section",
  import: "Section, SplitView",
  a11y: ["The title is a heading of the second level, so a screen reader jumps from section to section."],
  instead: [
    { when: "The title of a whole page, with its tabs and actions", use: "page-header" },
    { when: "A part people open only now and then", use: "collapsible" },
    { when: "The card around settings, under the heading", use: "settings-group" },
    { when: "A page for people who aren't signed in", use: "auth-layout" },
  ],
};
export const examples = [{ id: "people", title: "Members and networks", fn: "People" }];
export const kinds = [
  { name: "On a page of settings", says: "over a card", fn: "OnSettings", wide: true },
  { name: "In a sheet", says: "closer together, around what belongs to one key", fn: "InASheet", wide: true },
  { name: "In a document", says: "with a larger title on a line", fn: "InADocument", wide: true },
  { name: "With a column beside it", says: "for what leads through a long page; on a phone it goes under it", fn: "Split", wide: true },
];
export const conditions = [
  { name: "A long title keeps its action beside it", fn: "LongTitle", wide: true },
  { name: "Actions without room go under the title", fn: "Narrow", wide: true },
];

export function People() {
  return (
    <div className="w-full">
      <Section
        title="Members"
        description="People in the organization and their role."
        actions={
          <Button size="sm" leadingIcon={icons.add}>
            Invite
          </Button>
        }
      >
        <InsetContent>
          <List
            aria-label="Members"
            density="comfortable"
            items={members.slice(0, 3).map((m) => ({
              id: m.id,
              title: m.name,
              subtitle: m.email,
              leading: <Avatar name={m.name} size={32} decorative />,
              meta: <Badge>{m.preset}</Badge>,
            }))}
          />
        </InsetContent>
      </Section>
      <Section
        title="Allowed networks"
        actions={
          <Button size="sm" variant="ghost">
            Edit
          </Button>
        }
      >
        <p className="text-body text-fg-secondary">API keys work from every address.</p>
      </Section>
    </div>
  );
}
export function OnSettings() {
  return (
    <div className="w-full max-w-640">
      <Section
        spacing="settings"
        className="first:mt-0"
        title="Guardrails"
        actions={<Button size="sm" variant="quiet" icon={icons.edit} aria-label="Choose guardrails" />}
      >
        <SettingsGroup>
          <SettingsRow title="Secrets" description="Refuses requests that hold a key or a password." control={<Switch aria-label="Secrets" defaultChecked />} />
        </SettingsGroup>
      </Section>
      <Section spacing="settings" title="Content logging" description="Who may read it is up to each role.">
        <SettingsGroup>
          <SettingsRow title="Log request content" control={<Switch aria-label="Log request content" />} />
        </SettingsGroup>
      </Section>
    </div>
  );
}
export function InASheet() {
  return (
    <div className="flex w-440 max-w-full flex-col gap-32">
      <Section
        title="Models"
        spacing="none"
        actions={
          <Button size="sm" variant="ghost">
            Edit
          </Button>
        }
      >
        <p className="text-body text-fg-secondary">Every model its owner may use: 7 models.</p>
      </Section>
      <Section title="Usage, last 30 days" spacing="none">
        <KeyValue
          items={[
            { label: "Requests", value: "40,334" },
            { label: "Cost", value: "$53.12" },
          ]}
        />
      </Section>
    </div>
  );
}
export function InADocument() {
  return (
    <div className="w-full max-w-640">
      <Section title="Why a request is refused" rule>
        <p className="text-body text-fg-secondary">A key that reached its limit, a model its owner may not use, or a guardrail that found something.</p>
      </Section>
      <Section title="What an app gets to read" rule>
        <p className="text-body text-fg-secondary">The reason in one sentence, and when it may try again.</p>
      </Section>
    </div>
  );
}
export function Split() {
  return (
    <div className="w-full">
      <SplitView
        aside={
          <TableOfContents
            active="limits"
            items={[
              { id: "limits", label: "Limits" },
              { id: "budgets", label: "Budgets" },
              { id: "alerts", label: "Alerts" },
            ]}
          />
        }
      >
        <Section title="Limits" rule>
          <p className="text-body text-fg-secondary">A limit holds for a project, a member or one key. The strictest one decides.</p>
        </Section>
      </SplitView>
    </div>
  );
}
export function LongTitle() {
  return (
    <div className="w-360 max-w-full">
      <Section
        title="Zugelassene Netzwerke für Dienstkonten dieser Organisation"
        spacing="none"
        actions={
          <Button size="sm" variant="ghost">
            Bearbeiten
          </Button>
        }
      >
        <p className="text-body text-fg-secondary">API-Schlüssel gelten von jeder Adresse aus.</p>
      </Section>
    </div>
  );
}
export function Narrow() {
  return (
    <div className="w-360 max-w-full">
      <Section
        title="Verwendete Werte"
        description="Es gelten die Preise des Projekts."
        spacing="none"
        actions={
          <>
            <Button size="sm">Preis ändern</Button>
            <Button size="sm">Werte anpassen</Button>
          </>
        }
      >
        <KeyValue items={[{ label: "Kontext", value: "1.000.000 Tokens" }]} />
      </Section>
    </div>
  );
}
export function States() {
  return (
    <>
      <StateSection title="Sections: with actions, and without outer spacing">
        <div className="flex w-640 flex-col">
          <Section
            title="Members"
            description="People in the organization and their rights in it."
            actions={
              <Button size="sm" variant="secondary">
                Invite member
              </Button>
            }
          >
            <p className="text-body text-fg-secondary">5 members</p>
          </Section>
          <Section
            title="Mitglieder und Rechte in dieser Organisation"
            description="Wer sich anmelden darf und was jede Person sieht."
            actions={<Button size="sm">Einladen</Button>}
          >
            <p className="text-body text-fg-secondary">5 Mitglieder</p>
          </Section>
          <Section
            title="Allowed networks"
            actions={
              <Button size="sm" variant="ghost">
                Edit
              </Button>
            }
          >
            <p className="text-body text-fg-secondary">API keys work from every address.</p>
          </Section>
          <Section title="Why requests are refused" rule>
            <p className="text-body text-fg-secondary">A document's sections stand on a line.</p>
          </Section>
          <Section title="No outer spacing" spacing="none">
            <p className="text-body text-fg-secondary">Sits directly under the section above.</p>
          </Section>
        </div>
      </StateSection>
      <StateSection title="In a sheet, beside a column, and without room">
        <div className="flex w-640 flex-col gap-40">
          <InASheet />
          <Split />
          <LongTitle />
          <Narrow />
        </div>
      </StateSection>
    </>
  );
}
