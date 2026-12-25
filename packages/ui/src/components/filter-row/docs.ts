import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  FilterRow: {
    description:
      "The row between a page's header and its list or table: pill tabs at the start, filters at the end. It grows with its content instead of keeping a toolbar's 48px, and on a narrow screen the filters wrap under the tabs, at the start, and take the whole line, so a search can fill what the other filters leave. The tabs keep their own arrow keys; Left and Right move from filter to filter, which form their own toolbar.",
    props: {
      children: "Filters at the end of the row: a `Select`, a search `Input`. At the start when there are no tabs.",
      action:
        "What adds to the list below, at the right end of the row. The filters shrink first, then take a second line beside it; in a window narrower than 640px a `Button` with a `leadingIcon` keeps its icon alone where that saves the line, its name as its tooltip.",
      filtersLabel: "The name of the filters' toolbar. Defaults to \"Filters\" in the provider's language.",
      size: "By default `inset` in a settings column, and on a phone in every page with a gutter of its own; `md` elsewhere.",
      tabs: 'Pill tabs at the start of the row (`Tabs variant="pill"`). In a settings column their first label lines up with the title.',
    },
  },
} satisfies ComponentDocs;
