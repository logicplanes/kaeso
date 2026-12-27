import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Sheet: {
    description:
      "A panel that slides in from the edge of the screen, for details and longer forms: its title alone at the top with its actions and the close circle at the end edge, a hairline under it once the body scrolls and over the footer while content is below. While it slides out it keeps showing what it showed when it was open, so a page can let go of the row as soon as it closes. Content that loads by itself puts its own actions into the header and the foot with `Sheet.Actions` and `Sheet.Footer`, from wherever it stands in the sheet.",
    props: {
      actions:
        "What can be done with the thing it shows, in the header before the close circle: one or two buttons, the rest in a menu. `Sheet.Actions` puts them there from inside the content.",
      children: "The sheet's content. Give it a `key` for the thing it shows: when another one fills the sheet, it is read from its beginning.",
      defaultOpen: "Whether it starts open, when the component keeps its own state.",
      footer: "Actions that stay on screen while the content scrolls, such as Cancel and Save. `Sheet.Footer` puts them there from inside the content.",
      inline: "Render without a portal, for documentation and state matrices.",
      modal:
        "`false` keeps the page behind interactive, for an inspector: a press on the page leaves the sheet open, so the next row can fill it; Escape and the close circle close it. It leaves the page half of the window.",
      onOpenChange: "Called when it opens or closes.",
      open: "Whether it is open, when you control it.",
      side: "Leave it out: every sheet comes from the right. The next minor release removes it.",
      size: "The sheet's width: `sm` for a few facts, `md` for a key or a member, `lg` for a request.",
      subtitle:
        "The line under the title that tells it from others of the same name, shown whole. Text is set in mono, for an id such as `req_01J…`; anything else, such as a `KeyDisplay`, as it is.",
      title: "The sheet's heading, also its accessible name; a long one wraps.",
      trigger: "The element that opens it.",
    },
  },
} satisfies ComponentDocs;
