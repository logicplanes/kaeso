import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  KeyValue: {
    description:
      "Facts about one thing, a label and its value side by side. The column of labels is a share of the width, never of the longest label, so the values of every KeyValue in a sheet start on one edge; an ancestor may set another with `--k-width-kv-label`. No lines part the pairs, and the list begins with its first word: it needs no margin taken back. A value shows whole, with its line breaks; `wrap: false` cuts it to one line that takes focus and shows whole in a tooltip. An empty value shows a dash. Ids and keys take `mono`, and `copy` for what people paste elsewhere; the copy button shows under the pointer, with focus and on touch screens. `action` sits at the end of the pair's row, such as a button that renames or removes it.",
    props: {
      columns: "The grid layout's items to a row, from 480px of its container's width.",
      items: 'The pairs to show: `label`, `value`, and for a pair `copy`, `mono`, `action`, `wrap: false`, or `span: "row"` for a whole row of the grid.',
      layout: "Labels beside their values, above them, or above them in a grid of columns.",
    },
  },
} satisfies ComponentDocs;
