import { ParameterList, Section, Text, type Parameter } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

const search: Parameter[] = [
  { name: "query", type: "text", required: true, description: "What to look for, in plain words." },
  { name: "results", type: "whole number", fallback: "8", description: "How many results to return." },
  { name: "freshness", type: "text", fallback: "any", description: "How old a page may be.", values: ["any", "day", "week", "month"] },
  {
    name: "filters",
    type: "list of object",
    description: "Conditions every result has to meet.",
    fields: [
      { name: "field", type: "text", required: true, values: ["site", "language"] },
      { name: "value", type: "text", required: true },
    ],
  },
];
const many: Parameter[] = Array.from({ length: 24 }, (_, i) => ({ name: `field_${i + 1}`, type: "text" }));

export const meta = {
  title: "ParameterList",
  description: "What a tool or a call takes, one entry each: its name, its type, whether it is needed and what it means.",
  group: "Rows and tables",
  entry: "parameter-list",
  import: "ParameterList",
  keyboard: [["Enter Space", "Opens and closes the fields of an object, and shows the rest of a long list"]],
  a11y: [
    "It is a list, so a screen reader says how many entries there are; the fields of an object are a list of their own.",
    "After Show all, the keyboard goes on at the first entry it brought.",
  ],
  instead: [
    { when: "The schema as it was written, to read or copy", use: "json-view" },
    { when: "Facts about one thing", use: "key-value" },
    { when: "Settings people change here", use: "settings-group" },
  ],
};
export const examples = [{ id: "tool", title: "What a tool takes", fn: "Tool" }];
export const kinds = [
  { name: "With values", says: "when an entry takes only a few", fn: "Values", wide: true },
  { name: "With fields", says: "for an object, or each entry of a list", fn: "Fields", wide: true },
];
export const conditions = [
  { name: "Names alone", fn: "Bare", wide: true },
  { name: "Long", fn: "Long", wide: true },
];

export function Tool() {
  return (
    <div className="flex w-full max-w-560 flex-col gap-12">
      <Section spacing="none" title="What it takes">
        <ParameterList aria-label="What search_web takes" items={search} />
      </Section>
    </div>
  );
}
export function Values() {
  return (
    <div className="w-full max-w-560">
      <ParameterList aria-label="With values" items={search.slice(2, 3)} />
    </div>
  );
}
export function Fields() {
  return (
    <div className="w-full max-w-560">
      <ParameterList aria-label="With fields" items={search.slice(3)} />
    </div>
  );
}
export function Bare() {
  return (
    <div className="w-full max-w-560">
      <ParameterList aria-label="Names alone" items={[{ name: "id", required: true }, { name: "note" }]} />
    </div>
  );
}
export function Long() {
  return (
    <div className="w-full max-w-560">
      <ParameterList aria-label="A long list" initial={3} items={many} />
    </div>
  );
}

export function States() {
  return (
    <div className="flex flex-col gap-40">
      <StateSection title="Required, with a default, optional, with values, with fields">
        <div className="w-560">
          <ParameterList aria-label="Every kind" items={search} />
        </div>
      </StateSection>
      <StateSection title="Narrow, with long names and values">
        <div className="w-280">
          <ParameterList
            aria-label="Narrow"
            items={[
              {
                name: "a_name_that_is_longer_than_the_column_is_wide",
                type: "text or whole number",
                fallback: "https://example.com/a/very/long/default",
                description: "What it means, in a sentence that takes more than one line.",
                values: ["https://example.com/one", "https://example.com/two"],
              },
              { name: "id", required: true },
            ]}
          />
          <Text variant="small" tone="secondary">
            Text under it
          </Text>
        </div>
      </StateSection>
    </div>
  );
}
