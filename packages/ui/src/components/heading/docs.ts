import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Heading: {
    description: 'Deprecated: the next minor release removes it. `<Text as="h2" variant="title-sm">` is the same heading.',
    props: {
      balance: "Balances the lines of a heading that wraps.",
      level: "The heading level in the document, whatever its size.",
      size: "The type style, from `title-sm` to `display`.",
    },
  },
} satisfies ComponentDocs;
