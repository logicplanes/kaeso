import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Text: {
    description: "Words and figures on a page, in the few sizes and tones they have there.",
    props: {
      as: "The element it is: `p` for a paragraph, `h2` for a heading, whose size `variant` gives. A `span` otherwise.",
      children: "The text.",
      mono: "Geist Mono, for keys, ids, model ids and code.",
      tabular: "Figures as wide as one another, for those that stand in a column or change in place.",
      lines:
        "Below 1024px, wraps onto at most two lines and always keeps their room, so a line that arrives late, such as a chart's note, moves nothing under it; from 1024px it keeps one. What doesn't fit is in its tooltip.",
      tone: "The color: `secondary` for what one reads second, `tertiary` only for what says nothing by itself, such as a dash or never, a status tone only where the words say the same.",
      truncate:
        "One line with an ellipsis. Once it is cut, a tooltip shows all of it, under the pointer and by keyboard; inside a button or a link it is no stop of its own.",
      variant:
        "The size and what it is for. A title that wraps has lines of about one length. `micro` and `metric` are deprecated: the next minor release removes them.",
      weight: "The weight, when it differs from the type style's.",
    },
  },
} satisfies ComponentDocs;
