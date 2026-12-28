import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  TableOfContents: {
    description:
      '"On this page" beside the text: one row per heading, a subheading further in, the heading being read filled like the current page in a sidebar. One that was pressed stays marked until the reader scrolls on. A list taller than the window scrolls by itself and keeps the heading being read in sight.',
    props: {
      active: "The heading to mark, by its id, when the page knows it itself; otherwise the list follows what is being read.",
      collapsible:
        "Folds the list under its title, for the top of a page on a phone or tablet; it starts closed and marks no heading unless `active` names one.",
      items: "The headings in the order of the page: the `id` each has there, its words, and `depth` 1 for a subheading.",
      title: 'Defaults to "On this page" in the provider\'s language.',
    },
  },
} satisfies ComponentDocs;
