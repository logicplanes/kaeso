import { Icon, icons, type IconName } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Icon",
  description: "Kaeso's own icons, in currentColor. One icon per Kaeso concept, in a line form and a filled form.",
  group: "Small marks",
  entry: "icon",
  import: "Icon, icons",
  a11y: ["Icons are decorative by default (aria-hidden). Pass label when the icon alone carries meaning."],
};
export const examples = [
  { id: "sizes", title: "Sizes", fn: "Sizes", description: "14, 16, 18, 20, 24." },
  { id: "filled", title: "Filled", fn: "Filled", description: "The selected page's icon, as in the sidebar." },
  { id: "vocabulary", title: "Vocabulary", fn: "Vocabulary" },
];
export function Sizes() {
  return (
    <div className="flex items-end gap-16 text-fg">
      {(["xs", "sm", "md", "lg", "xl"] as const).map((s) => (
        <Icon key={s} icon={icons.key} size={s} />
      ))}
    </div>
  );
}
export function Filled() {
  return (
    <div className="grid grid-cols-6 gap-16 text-fg sm:grid-cols-12">
      {([icons.overview, icons.usage, icons.project, icons.provider, icons.members, icons.settings] as const).flatMap((icon, i) => [
        <Icon key={i} icon={icon} size="lg" />,
        <Icon key={`${i}-filled`} icon={icon} size="lg" filled />,
      ])}
    </div>
  );
}
export function Vocabulary() {
  return (
    <div className="grid w-full grid-cols-2 gap-x-8 gap-y-4 sm:grid-cols-4 sm:gap-x-16">
      {(Object.keys(icons) as IconName[]).map((n) => (
        <div key={n} className="flex min-h-32 items-center gap-8 text-small text-fg-secondary">
          <Icon icon={icons[n]} size="sm" className="text-fg" />
          <Icon icon={icons[n]} size="sm" filled className="text-fg" />
          <span className="mono min-w-0 text-caption wrap-anywhere sm:text-small">{n}</span>
        </div>
      ))}
    </div>
  );
}
export function States() {
  return (
    <>
      <StateSection title="Sizes">
        <Sizes />
      </StateSection>
      <StateSection title="Filled">
        <Filled />
      </StateSection>
      <StateSection title="Vocabulary">
        <Vocabulary />
      </StateSection>
    </>
  );
}
