import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Table: {
    description:
      "A plain table for a small amount of data that is only read; use `DataTable` for sorting, choosing, opening and many rows. Its text stands on the page's edge, its rows are 40px like DataTable's, each with a hairline at its foot, under a head on the strong line. A cell that wraps makes its row grow, and the first lines of a row stand on one line, also beside a provider's mark. Wider than its place, it scrolls sideways inside its own box, which then takes the focus under the table's name. Give it an `aria-label`, put figures at `align=\"end\"`, and keep names and ids on one line with `className=\"whitespace-nowrap\"`.",
    props: {
      density: "`default` goes by the table's room: 24px between columns, 16px on a narrow page and from five columns on. `compact` is always 16px.",
    },
  },
} satisfies ComponentDocs;
