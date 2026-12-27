import { Avatar, List, SWATCHES, Text, icons } from "@logicplanes/kaeso-ui";
import { members, org, projects } from "~/fixtures/kaeso";
import { StateCell, StateMatrix, StateRow, StateSection } from "~/lib/states";

export const meta = {
  title: "Avatar",
  description: "Shows whose something is, or who did it: a person, an organization, a project or a service account.",
  group: "Small marks",
  entry: "avatar",
  import: "Avatar",
  a11y: [
    "Beside the name it is decorative; pass it so, or the name is read twice.",
    "Alone it is a picture with the name as its text, and says it to the pointer in a tooltip. A finger can't open that: where the name matters, write it.",
    "A person acting through an agent is one picture named after both, in the page's language.",
    "Every agent looks the same; write its model family with useModelName where it matters.",
  ],
  instead: [
    { when: "A page, a setting or an action", use: "icon" },
    { when: "The app a request came from", use: "provider-and-model" },
    { when: "Kaeso itself", use: "logo" },
  ],
};
export const examples = [
  { id: "activity", title: "Who did what", fn: "Activity" },
  { id: "projects", title: "Projects in a list", fn: "Projects", description: "A project has the same color in its mark, its bars and its place in a legend." },
];
export const kinds = [
  { name: "Person", says: "round, with a picture or a letter", fn: "Person" },
  { name: "Organization", says: "square, with a picture or a letter", fn: "Organization" },
  { name: "Project", says: "square, in the one color it has everywhere", fn: "Project" },
  { name: "Service account", says: "an icon, because nobody is behind it", fn: "Service" },
  { name: "Agent", says: "one face for every agent", fn: "Agent" },
  { name: "Person with an agent", says: "for what an agent did in someone's name", fn: "ThroughAnAgent" },
  { name: "Group", says: "for several people; the figure names the rest", fn: "Group" },
];
export const conditions = [
  { name: "A picture that doesn't load", fn: "Failed" },
  { name: "A sign before the name", fn: "Sign" },
  { name: "A name in Chinese", fn: "Chinese" },
];

const ADA = "/demos/person.svg";
const NORTHWIND = "/demos/organization.svg";
const HELPER = { name: "Release helper", model: "claude" };

export function Activity() {
  return (
    <div className="w-full">
      <List
        aria-label="Audit log"
        density="comfortable"
        items={[
          {
            id: "key",
            title: "Key created",
            subtitle: "Ada Okafor · ci-deploy",
            leading: <Avatar name="Ada Okafor" src={ADA} size={32} decorative />,
            date: "14:05",
          },
          {
            id: "alias",
            title: "Alias changed",
            subtitle: "Lin Park · via Release helper (Claude)",
            leading: <Avatar name="Lin Park" agent={HELPER} size={32} decorative />,
            date: "13:48",
          },
          {
            id: "dataset",
            title: "Dataset items added",
            subtitle: "checkout-worker (service account)",
            leading: <Avatar kind="service" name="checkout-worker" size={32} decorative />,
            date: "13:20",
          },
        ]}
      />
    </div>
  );
}
export function Projects() {
  return (
    <div className="w-full">
      <List
        aria-label="Projects"
        items={projects.map((p, i) => ({
          id: p.id,
          title: p.name,
          leading: <Avatar name={p.name} kind="org" color={SWATCHES[i]} size={20} decorative />,
          meta: (
            <Text variant="small" tone="secondary" tabular>
              {p.keys} keys
            </Text>
          ),
        }))}
      />
    </div>
  );
}
export function Person() {
  return (
    <div className="flex items-center gap-12">
      <Avatar name="Ada Okafor" src={ADA} size={32} />
      <Avatar name="Lin Park" size={32} />
    </div>
  );
}
export function Organization() {
  return (
    <div className="flex items-center gap-12">
      <Avatar name="Northwind Labs" kind="org" src={NORTHWIND} size={32} />
      <Avatar name="Harbor Studio" kind="org" size={32} />
    </div>
  );
}
export function Project() {
  return (
    <div className="flex items-center gap-12">
      {projects.map((p, i) => (
        <Avatar key={p.id} name={p.name} kind="org" color={SWATCHES[i]} size={32} />
      ))}
    </div>
  );
}
export function Service() {
  return <Avatar kind="service" name="checkout-worker" size={32} />;
}
export function Agent() {
  return <Avatar kind="agent" name="Release helper" size={32} />;
}
export function ThroughAnAgent() {
  return (
    <div className="flex items-center gap-12">
      <Avatar name="Ada Okafor" src={ADA} agent={{ name: "Release helper", model: "claude" }} size={32} />
      <Avatar name="Lin Park" agent={{ name: "Release helper", model: "claude" }} size={32} />
    </div>
  );
}
export function Group() {
  return <Avatar.Group people={members} max={3} size={32} />;
}
export function Failed() {
  return <Avatar name="Mira Sato" src="/demos/missing-picture.png" size={32} />;
}
export function Sign() {
  return <Avatar name="🚀 Launch" kind="org" color={SWATCHES[3]} size={32} />;
}
export function Chinese() {
  return <Avatar name="李娜" size={32} />;
}

const SIZES = [20, 24, 28, 32, 40] as const;
const SURFACES = [
  { label: "Panel", className: "" },
  { label: "Row hover", className: "bg-fill-1 controls-on-fill" },
  { label: "Selected row", className: "bg-fill-2 controls-on-fill" },
  { label: "Card", className: "bg-raised shadow-xs" },
];
const EVERY = [
  { label: "Person", of: { name: "Ada Okafor" } },
  { label: "Its picture", of: { name: "Ada Okafor", src: ADA } },
  { label: "Organization", of: { name: org.name, kind: "org" } },
  { label: "Project", of: { name: "Support triage", kind: "org", color: SWATCHES[1] } },
  { label: "Service account", of: { name: "checkout-worker", kind: "service" } },
  { label: "Another icon", of: { name: "Platform key", kind: "service", icon: icons.key } },
  { label: "Agent", of: { name: "Release helper", kind: "agent" } },
  { label: "Through an agent", of: { name: "Ada Okafor", agent: HELPER } },
  { label: "Picture and agent", of: { name: "Ada Okafor", src: ADA, agent: HELPER } },
] as const;

export function States() {
  return (
    <>
      <StateMatrix title="Every kind at every size" columns={SIZES.map((s) => `${s}px`)}>
        {EVERY.map(({ label, of }) => (
          <StateRow key={label} label={label}>
            {SIZES.map((s) => (
              <StateCell key={s} id={`${label}-${s}`}>
                <Avatar {...of} size={s} />
              </StateCell>
            ))}
          </StateRow>
        ))}
      </StateMatrix>
      <StateSection title="On every surface it sits on">
        <div className="flex flex-col gap-8">
          {SURFACES.map((surface) => (
            <div key={surface.label} className={`flex h-44 w-400 items-center gap-8 rounded-item px-12 ${surface.className}`}>
              <span className="flex-1 text-small text-fg-secondary">{surface.label}</span>
              <Avatar name="Lin Park" />
              <Avatar name={org.name} kind="org" />
              <Avatar name="checkout-worker" kind="service" />
              <Avatar name="Lin Park" agent={HELPER} />
              <Avatar.Group people={members} max={3} />
            </div>
          ))}
        </div>
      </StateSection>
      <StateSection title="Wide and narrow letters, a sign before the name, a sign alone">
        <div className="flex items-center gap-12">
          {["Mira Sato", "Wen Li", "Ingrid Berg", "Émile Roy", "李娜", "🚀 Launch", "🚀"].map((name) => (
            <Avatar key={name} name={name} />
          ))}
        </div>
      </StateSection>
      <StateSection title="Groups">
        <div className="flex items-center gap-16">
          {SIZES.map((s) => (
            <Avatar.Group key={s} people={members} max={2} size={s} />
          ))}
        </div>
      </StateSection>
    </>
  );
}
