import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  CommandPalettePending: {
    description: "The window of a `CommandPalette` while its code loads, so it opens at the press and shows what is typed meanwhile.",
    props: {
      query: "What was typed so far.",
    },
  },
} satisfies ComponentDocs;
