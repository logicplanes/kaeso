import { Button, KeyValue, Logo, icons } from "@logicplanes/kaeso-ui";
import { StateCell, StateMatrix, StateRow, StateSection } from "~/lib/states";

export const meta = {
  title: "Logo",
  description: "Kaeso's own name and sign: they say whose page, app or picture this is.",
  group: "Small marks",
  entry: "logo",
  import: "Logo",
  a11y: [
    "The accessible name is “Kaeso”.",
    "A logo that is a link is named after the page it leads to, such as “Kaeso home”: name the link and pass decorative.",
    "It has the color of the text around it, also where the system sets the colors.",
  ],
  instead: [
    { when: "A provider's, a model maker's or an app's logo", use: "provider-and-model" },
    { when: "The picture of a person, an organization or a project", use: "avatar" },
    { when: "A page with a sidebar: the frame brings the wordmark", use: "app-frame" },
    { when: "A sign-in page: it has the wordmark in its corner", use: "auth-layout" },
  ],
};
export const examples = [{ id: "page", title: "At the top of a page", fn: "TopOfAPage" }];
export const kinds = [
  { name: "Wordmark", says: "alone, at the top left of a page or an app", fn: "Wordmark" },
  { name: "Mark", says: "for a picture where the name already stands in words", fn: "Mark" },
  { name: "Mark cut to a square", says: "for an app's icon or a browser's tab", fn: "Square" },
  { name: "Mark and name together", says: "for a picture outside Kaeso, such as the head of a README", fn: "Lockup" },
];
export const conditions = [
  { name: "On a dark or a light ground", fn: "OnInk" },
  { name: "Each at its smallest size", fn: "Smallest" },
];
export function TopOfAPage() {
  return (
    <div className="flex w-480 max-w-full flex-col gap-24">
      <div className="flex items-center justify-between gap-12">
        <Logo.Wordmark size="nav" />
        <Button size="sm" trailingIcon={icons.openExternal}>
          Open in Kaeso
        </Button>
      </div>
      <KeyValue
        items={[
          { label: "Cost this month", value: "$184.20" },
          { label: "Requests", value: "60,959" },
          { label: "Most used model", value: "GPT-6.1 Terra" },
        ]}
      />
    </div>
  );
}
export function Wordmark() {
  return <Logo.Wordmark size="nav" />;
}
export function Mark() {
  return <Logo.Mark size="xl" />;
}
export function Square() {
  return <Logo.Icon size="xl" />;
}
export function Lockup() {
  return <Logo.Lockup size="md" />;
}
export function OnInk() {
  return (
    <div className="material-primary rounded-group px-24 py-20">
      <Logo.Wordmark size="nav" />
    </div>
  );
}
export function Smallest() {
  return (
    <div className="flex flex-wrap items-center justify-center gap-24">
      <Logo.Wordmark size="nav" />
      <Logo.Mark size="sm" />
      <Logo.Lockup size="sm" />
    </div>
  );
}
export function States() {
  return (
    <>
      <StateSection title="Mark and wordmark">
        <div className="flex flex-col items-start gap-24 sm:flex-row sm:items-center">
          <Logo.Mark size="xl" />
          <Logo.Icon size="xl" />
          <Logo.Wordmark />
        </div>
      </StateSection>
      <StateMatrix title="Every size" columns={["sm", "md", "lg", "xl"]}>
        <StateRow label="Mark">
          {(["sm", "md", "lg", "xl"] as const).map((size) => (
            <StateCell key={size} id={`mark-${size}`}>
              <Logo.Mark size={size} />
            </StateCell>
          ))}
        </StateRow>
        <StateRow label="Icon">
          {(["sm", "md", "lg", "xl"] as const).map((size) => (
            <StateCell key={size} id={`icon-${size}`}>
              <Logo.Icon size={size} />
            </StateCell>
          ))}
        </StateRow>
      </StateMatrix>
      <StateSection title="Lockup and wordmark sizes">
        <div className="flex flex-wrap items-start gap-x-40 gap-y-24">
          <div className="flex flex-col items-start gap-16">
            {(["sm", "md", "lg"] as const).map((size) => (
              <Logo.Lockup key={size} size={size} />
            ))}
          </div>
          <div className="flex flex-col items-start gap-16">
            {(["nav", "sm", "md", "lg"] as const).map((size) => (
              <Logo.Wordmark key={size} size={size} />
            ))}
          </div>
        </div>
      </StateSection>
      <StateSection title="In the color of its place">
        <div className="flex flex-wrap items-center gap-24 text-fg-secondary">
          <Logo.Wordmark size="nav" />
          <OnInk />
        </div>
      </StateSection>
    </>
  );
}
