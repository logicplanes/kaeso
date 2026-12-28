import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Status: {
    description:
      'The state a thing is in, as one word in its color: "Up", "Signed out", "Failed". Never color alone; a word too long for its place ends in an ellipsis and shows whole on hover and focus.',
    props: {
      children: "The word that carries the meaning.",
      hint: "Why it is so, in one sentence: a tooltip, a stop for the keyboard, and read out after the word. Not inside something one can press.",
      icon: "A mark before the word in the same color, e.g. `icons.success` for “Up to date”.",
      size: "The text size: 14px, or 13px (`sm`) in a list's row, with a 14px icon.",
      wrap: "Shows a long one in several lines instead of cutting it: on a page, in a sheet or a settings row, where a finger has no tooltip to open.",
      tone: "What the state means for whoever reads it. In a list or table the state every row should have is `neutral`, so the others stand out.",
    },
  },
} satisfies ComponentDocs;
