import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Empty: {
    description:
      "Every state of a place that has nothing to show: nothing yet, nothing that matches, nothing the person may see, or something that couldn't load. On a page (`lg`) and in a sheet or a dialog step (`md`) it fills the room under the header: a strong title, one sentence and at most one primary action, with a link to read more beside it where that helps, centred two fifths of the way down, under the place's icon, small and without a tile. Where a chart would be (`sm`) it is small and centred in its room. In a section, a card, a cell or a sheet's tab (`compact`) it is one quiet line on the text's edge where the rows would be, muted when it stands alone: what adds the first stands on the section's heading line, and only what is about the line itself, such as Try again or Clear search, at its end. On a settings page (`card`) it is the card where the rows would be, as tall on every page, with the icon and the action that adds the first. Given to a List or a DataTable as `empty`, it stands on a page as it does without a list, two fifths down the room that is left; under a table's head it is a size smaller and without an icon, and in a card it is the one row, whatever its size. An error (`tone=\"error\"`) is announced as an alert and colours only its icon. On an edge-to-edge page body it keeps the gutter itself; on a padded surface it uses the surface's padding. The title is a heading (h2), except in a line.",
    props: {
      actions:
        "The one action that makes something appear, or Try again for an error; a quiet link to read more may follow it. Leave it out when the page's header already offers the same action.",
      children: "Anything that belongs under the actions, such as a short list of what will show here.",
      description: "One sentence: what this place holds and the next step, or what happened.",
      icon: "The place's own icon, as in the navigation, so the empty page reads as that place: small, above the words, on pages, in whole sheets and in a settings page's card only. Never decoration, and left out under a table's head.",
      size: "How much room it takes: a whole page (`lg`), a whole sheet (`md`), a settings page's card (`card`), a chart's room (`sm`) or one line in a section, a card or a cell (`compact`).",
      title: "What is missing or what failed, in a few words.",
      tone: "`error` when something couldn't load: an alert, with the icon in the danger colour.",
    },
  },
} satisfies ComponentDocs;
