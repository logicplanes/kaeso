import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Tabs: {
    description:
      "Leads between the views of a page (`pill`) or the parts of one thing (`underline`). A `Tabs.Tab` takes an `icon`, a `count` where it opens a list of its own, and `disabled` with a `disabledReason`; one somebody may never open is better left out, and one tab alone needs no row. A row without room scrolls, and the chosen tab stays in view.",
    props: {
      children: "The tab list and the panels.",
      defaultValue: "The selected tab on first render.",
      onValueChange: "Called with the selected tab.",
      value: "The selected tab, when you control it.",
      variant: "`pill`, filled, for the views of a page in its header or over its list; `underline` for the parts of one thing, over their content.",
    },
  },
} satisfies ComponentDocs;
