import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  PhoneNav: {
    description:
      "An app's navigation on a phone, filling the screen: where one is and the button that closes it, a search field, the pages of an area and, in the thumb's reach, the areas. It stands in an `AppFrame` with `phoneScreen`.",
    props: {
      "aria-label": "Names the navigation for screen readers.",
      place: "Where one is, as a `PhoneNav.Place`, beside the button that closes the menu.",
      search: "Under it, as a `PhoneNav.Search`. What it finds takes the pages' place.",
      areas: "At the foot, as `PhoneNav.Area`s of one short word each; where a word doesn't fit, all of them leave and the pictures stay.",
      said: "What the search found, in words, for screen readers; it is said once typing rests.",
      shows: "Names what the list shows, such as the area: another one arrives instead of changing in place, at its own top.",
      children: "The pages, as `PhoneNav.Group`s: `tiles` for pages with short names, `rows` for places and whatever people named themselves.",
    },
  },
} satisfies ComponentDocs;
