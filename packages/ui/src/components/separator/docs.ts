import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Separator: {
    description:
      "A line between two things, as an element of its own. Space and tone come first; where a box already has the edge the line belongs to, draw it there instead: `hairline-t` or `hairline-b`, and rows of a `List` or a `Table` bring theirs.",
    props: {
      label: 'A few words in the middle of a horizontal line ("or"). Long ones break into lines, and a piece of the line stays on both sides.',
      orientation:
        "Across, as wide as its container, or upright, as high as its row. An upright one that is shorter than its row needs `self-center` beside its height.",
      tone: "The faint line between parts of one thing, or `default`, a clearer one between regions. Two are marks that part nothing and aren't read out: `ink`, a quotation's rule in the text colour (2px wide when vertical), and `marker`, a list item's short hairline. `strong` is deprecated: the next minor release removes it.",
    },
  },
} satisfies ComponentDocs;
