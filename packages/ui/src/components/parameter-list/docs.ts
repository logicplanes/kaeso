import type { ComponentDocs } from "@logicplanes/taso/parts";

export const docs = {
  ParameterList: {
    description:
      "What a tool, a call or a template takes, one entry each: its name as it is typed, its type in words, whether it is required or what it is when left out, and what it means. The values of a choice stand under it, and the fields of an object open in their place. A long list shows its first entries and a button for all.",
    props: {
      "aria-label": "The list's accessible name.",
      initial: "How many entries stand there before the rest is asked for (20).",
      items:
        "The entries: `name`, and what is known of `type` in words, `required`, `fallback` for the value without one, `description`, `values` when it takes only those, and `fields` of an object or of each entry of a list.",
    },
  },
} satisfies ComponentDocs;
