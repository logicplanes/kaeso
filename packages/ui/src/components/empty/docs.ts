import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Empty: {
    description:
      "Every state of a place that has nothing to show: nothing yet, nothing that matches, nothing the person may see, or something that couldn't load. A strong title, one sentence and at most one primary action, with a link to read more beside it where that helps. On a page (`lg`) and in a section (`md`) it hangs from the gutter the page's title and rows start on, under an optional icon of the place in a quiet tile; in a card, a dashboard cell or a sheet (`sm`) it sits at the top on the card's text edge; in a table or list row (`compact`) it is one short statement, centered. An error (`tone=\"error\"`) is announced as an alert and colours only its icon. On an edge-to-edge page body it keeps the 24px gutter itself; on a padded surface it uses the surface's padding; inside a card it keeps 20px off the card's edges, like the card's rows. The title is a heading (h2) at every size.",
    props: {
      actions:
        "The one action that makes something appear, or Try again for an error; a quiet link to read more may follow it. Leave it out when the page's header already offers the same action.",
      children: "Anything that belongs under the actions, such as a short list of what will show here.",
      description: "One sentence: what this place holds and the next step, or what happened.",
      icon: "The place's own icon, as in the navigation, so the empty page reads as that place. Shown on pages and sections only; never decoration.",
      size: "How much room it takes: a whole page (`lg`), a section (`md`), a card, cell or sheet (`sm`) or a row (`compact`).",
      title: "What is missing or what failed, in a few words.",
      tone: "`error` when something couldn't load: an alert, with the icon in the danger colour.",
    },
  },
} satisfies ComponentDocs;
