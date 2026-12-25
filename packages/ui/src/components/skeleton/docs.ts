import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Skeleton: {
    description:
      "A placeholder in the shape of the content that is loading. It takes its place at once but stays unseen for its first 150 ms, so a faster load shows nothing. It is hidden from screen readers, so the region it stands in for sets `aria-busy` while it loads (List, DataTable and a tile Stat do); one that stands alone, such as a sheet's or a section's, sets `announce` to speak for itself. In forced colours it keeps an outline.",
    props: {
      announce:
        'For a skeleton with no busy region around it, such as a sheet or a section still loading: a polite status next to it says "Loading", or the string, after 300 ms, so screen readers hear it and a faster load says nothing. The shapes stay hidden.',
      lines:
        'Stands in for that many lines of text, the last one shorter, and takes the place of `shape`; with `shape="fields"`, how many label and value pairs.',
      shape:
        "The shape it stands in for: a line of text, a few words inside a line of text, a text that is known already, a control, a circle, a 48px trend line, a sheet's label and value pairs, or a block.",
      text: "A text that is known before the rest, such as a setting's title or hint: bars as long as it is, on as many lines as it takes, so nothing under it moves once it shows. Takes the place of `shape`.",
    },
  },
} satisfies ComponentDocs;
