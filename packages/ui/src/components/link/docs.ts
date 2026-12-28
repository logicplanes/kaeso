import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Link: {
    description: "A link. Router links come from `LinkProvider`.",
    props: {
      children: "The link's text.",
      external: "Opens in a new tab, adds rel and a ↗. Detected from the href when not set.",
      href: "The address the link goes to.",
      mark: "The ↗ of a link that opens in a new tab. `false` leaves it out in a text whose links all lead outside; screen readers still hear it.",
      variant:
        "In a sentence, underlined (`inline`); on a line of its own under a form or beside a button, with a touch target a finger can hit (`action`); in a foot or beside facts, grey until hovered (`quiet`); the name of a thing that leads to its page, in a list or a table, underlined on hover (`standalone`); inside a heading that links to itself (`heading`); or a page to read next on a flat plate, its name strong and a sentence under it (`card`).",
    },
  },
} satisfies ComponentDocs;
