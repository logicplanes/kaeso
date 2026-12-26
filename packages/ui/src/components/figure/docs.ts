import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Figure: {
    description:
      "Used inside Kaeso; no component to choose. A diagram or image set apart from the text: centred on a flat plate, its caption hung from the plate's left edge under a hairline at its foot, scrolling sideways only when it can't shrink to fit.",
    props: {
      caption: "A few words at the figure's foot that say what it shows, such as a diagram's title.",
      children: "What the figure shows, usually a ThemeImage.",
      fit: "Whether a figure wider than its column scrolls sideways, as a diagram does, or shrinks to fit, as a screenshot does.",
      focus: "Where a figure wider than its column starts, as a share of its width: 0.5, the middle, by default.",
      label: "The name of the figure's scrolling region, read by screen readers; give each figure on a page its own.",
      surface: "The figure's background: a flat plate like a code block's, or none, with the caption under a hairline.",
    },
  },
} satisfies ComponentDocs;
