import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Tag: {
    description:
      "A thing in a pill that one can press, switch on and off or take away: a request's tag, a column to show, an address in a field, a file. It looks like what it does: a ring where it answers a press, a fill where it only stands there. A word that says what kind something is, is a Badge. A label longer than its room ends in an ellipsis and shows whole on hover and focus.",
    props: {
      children: "The tag's text; a mark may stand before it.",
      hint: "One sentence more, as a tooltip that opens by keyboard too: why it isn't accepted, or what a press does.",
      icon: "An icon before the text.",
      invalid: "Marks a value that isn't accepted: a red ring, red text and an error icon named \"Not accepted\", so it doesn't rest on color.",
      onClick: "Makes it a button.",
      onRemove: "Shows a cross at its end; called with the click.",
      pressed: "For what is on or off, with `onClick`: sets aria-pressed. On it is filled, off it has its ring alone; its size stays.",
      removeLabel: "The cross's accessible name. Defaults to \"Remove\" and the label in the provider's language.",
      size: "`md` in a field, a bar or on its own; `sm` in a row, or where there are many.",
      variant: "Deprecated: the next minor release removes it. A tag looks like what it does.",
    },
  },
} satisfies ComponentDocs;
