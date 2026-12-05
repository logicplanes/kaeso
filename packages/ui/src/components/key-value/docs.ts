import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  KeyValue: {
    description:
      "Label and value pairs (13/500 secondary label, 14 value), copyable values, each pair a row with a hairline at its foot; values line up on one edge. Side by side for sheets; label above value in columns (`grid`) where a sheet is wide enough for two or more to a row. A value or grid label that doesn't fit ends in an ellipsis, takes focus and shows whole in a tooltip. A value that wraps (`wrap`) keeps its line breaks. Side by side, the label column grows to its longest label up to 240px, and longer labels wrap; a label and its value share their first line's baseline, however many lines either takes. Ids and keys (`mono`) are 13px, like ids everywhere in the library. A pair's `action`, such as a button that removes it, sits at the end of its row.",
    props: {
      columns: "The grid layout's items to a row, from 480px of its container's width.",
      items: "The pairs to show.",
      layout: "Keys beside values in columns, in a grid, or stacked above them.",
    },
  },
} satisfies ComponentDocs;
