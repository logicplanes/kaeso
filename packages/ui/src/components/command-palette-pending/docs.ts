import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  CommandPalettePending: {
    description:
      "The state of a `CommandPalette` whose code still loads, never a component to choose: its window opens at the press and shows what is typed meanwhile.",
    props: {
      query: "What was typed so far.",
    },
  },
} satisfies ComponentDocs;
