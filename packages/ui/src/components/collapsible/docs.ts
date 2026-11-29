import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Collapsible: {
    description:
      "A disclosure row: a pill with the title 12px in and a chevron at its end that turns in 180ms, the content on the title's line; it opens at its full height and fades the content in, and closes at once.",
    props: {
      children: "The content that shows when it is open.",
      defaultOpen: "Whether it starts open, when the component keeps its own state.",
      hint: "Secondary text at the end of the row.",
      onOpenChange: "Called when it opens or closes.",
      open: "Whether it is open, when you control it.",
      title: "The heading that opens and closes it.",
    },
  },
} satisfies ComponentDocs;
