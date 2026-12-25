import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  AppSidebarFilter: {
    description: "A field under an app sidebar's title that filters its rows, such as the settings by name.",
    props: {
      label: "What the field filters, read by screen readers and shown while it is empty, such as “Search settings”.",
      onClear: "Empties the field: Escape does it too, and a clear button shows while it holds text.",
    },
  },
} satisfies ComponentDocs;
