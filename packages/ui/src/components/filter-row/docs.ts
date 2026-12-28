import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  FilterRow: {
    description: "Deprecated: the next minor release removes it. `Toolbar` takes the same tabs, filters and action.",
    props: {
      action: "What adds to the list below, as `Toolbar`'s `action`.",
      "aria-label": 'What the controls are for, such as "Filter requests", for screen readers. Defaults to "Filters" in the provider\'s language.',
      children: "The filters, as `Toolbar`'s children.",
      filtersLabel: "The name of the filters' toolbar: `Toolbar`'s `aria-label`.",
      size: "The room around the row, as `Toolbar`'s `size`.",
      tabs: "The list's own views, as `Toolbar`'s `tabs`.",
    },
  },
} satisfies ComponentDocs;
