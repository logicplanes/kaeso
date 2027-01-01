import { Button, SearchMenu, icons } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "SearchMenu",
  description: "A menu with a search at its top, for more choices than one looks through: what to filter by, what to add.",
  group: "Layers",
  entry: "search-menu",
  import: "SearchMenu",
  keyboard: [
    ["Up Down", "Moves; wraps at the ends"],
    ["Type", "Narrows the list"],
    ["Enter", "Chooses"],
    ["Escape", "Closes and returns focus"],
  ],
  a11y: ["A dialog that holds a combobox and its list; the focus stays in the search."],
  instead: [
    { when: "A few actions or choices", use: "menu" },
    { when: "One value out of many, kept in a form", use: "select" },
    { when: "Any page or action, by its name", use: "command-palette" },
  ],
};
export const examples = [{ id: "filters", title: "What to filter by", fn: "Filters" }];

const groups = [
  {
    id: "who",
    label: "Sent by",
    items: [
      { value: "key", label: "Key" },
      { value: "member", label: "Member" },
      { value: "client", label: "Client" },
    ],
  },
  {
    id: "model",
    label: "Model and route",
    items: [
      { value: "model", label: "Model" },
      { value: "provider", label: "Provider" },
      { value: "alias", label: "Alias" },
    ],
  },
];
const search = {
  title: "Add filter",
  placeholder: "Find a filter",
  emptyText: "No filter by that name",
  trigger: <Button leadingIcon={icons.add}>Add filter</Button>,
};
export function Filters() {
  return <SearchMenu {...search} groups={groups} onSelect={() => {}} />;
}

export const kinds = [{ name: "Open", says: "with its groups", fn: "Open" }];
export const conditions = [{ name: "Nothing found", fn: "NothingFound" }];
export function Open() {
  return <SearchMenu inline {...search} groups={groups} onSelect={() => {}} />;
}
export function NothingFound() {
  return <SearchMenu inline {...search} groups={[]} onSelect={() => {}} />;
}
export function States() {
  return (
    <StateSection title="Open, and nothing found">
      <div className="flex flex-wrap items-start gap-32">
        <Open />
        <NothingFound />
      </div>
    </StateSection>
  );
}
