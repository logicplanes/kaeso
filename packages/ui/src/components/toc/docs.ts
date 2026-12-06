import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  TableOfContents: {
    description:
      '"On this page" beside the text: one row per heading between hairlines, the heading in view at full strength with the line under it in ink, the others faded. A subheading\'s row and its line start 12px in. A list taller than the window scrolls by itself and keeps the heading in view inside it.',
    props: {
      active: "Controlled active id; otherwise it follows the scroll position.",
      collapsible:
        "Folds the list under its title, for the top of a page on a phone or tablet; it starts closed and marks no heading unless `active` names one.",
      items: "The headings to list, with their depth.",
      title: 'Defaults to "On this page" in the provider\'s language.',
    },
  },
} satisfies ComponentDocs;
