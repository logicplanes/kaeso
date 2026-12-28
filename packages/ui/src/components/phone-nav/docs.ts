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
      shows: "Names what the list shows, such as the area: another one is built anew and starts at its own top.",
      children: "The pages, as `PhoneNav.Group`s: pages with short names in two columns, places and whatever people named themselves in rows.",
    },
  },
  "PhoneNav.Place": {
    description: "Where one is, on the menu's first line. With `onClick` it is a button that leads to the other places.",
    props: {
      avatar: "The place's picture, 24px.",
      children: "The place's name; one too long for the line ends in an ellipsis.",
      description: "What pressing it does, read after the name.",
      onClick: "Shows the other places instead of the pages, and the pages again. Leave it out where there is nowhere else to go.",
      open: "The other places are shown.",
    },
  },
  "PhoneNav.Search": {
    description: "Finds a page by its name. Escape and the cross empty it, and the focus stays in it.",
    props: {
      label: "What it finds, read by screen readers and shown while it is empty.",
      onBlur: "Called when the focus leaves the field.",
      onFocus: "Called when the field gets the focus, such as to load what the search needs.",
      onSubmit: "Enter opens the first thing found.",
      onValueChange: "Called with the text after every change.",
      value: "The text in the field.",
    },
  },
  "PhoneNav.Group": {
    description: "Pages or places that belong together, under a heading.",
    props: {
      action: "At the end of the heading's line: one quiet button for all of them, such as the one that leads to another organization's.",
      children: "The pages or places, as `PhoneNav.Item`s.",
      label: "The heading.",
      shape: "`tiles` puts pages of short names in two columns, `rows` gives places and whatever people named themselves the whole width (default).",
    },
  },
  "PhoneNav.Item": {
    description: "A page or a place. A name too long for its row takes a second line, since nothing hovers on a phone to show it whole.",
    props: {
      active: "The page or place one is on.",
      children: "Its name.",
      external: "Opens in a new tab.",
      hint: "What it is, quietly at the row's end, for something found among others; it gives way to the name.",
      href: "Where it leads.",
      icon: "The page's icon.",
      leading: "In place of an icon: a project's or an organization's picture, 20px.",
      mark: "What needs the person there, read after the name: a small mark at the row's end.",
      onClick: "What it does, where it leads to no page.",
      onSelect: "Follows a plain press of the link itself, such as another project on the same page; a press with a key stays the browser's.",
      quiet: "Quieter than the rows above it, such as the way to all of them.",
      stays: "What it does happens in the menu, which stays open.",
    },
  },
  "PhoneNav.Area": {
    description: "An area of the app, at the foot.",
    props: {
      active: "The menu shows this area's pages.",
      avatar: "In place of an icon: the person's picture, 20px.",
      href: "Leads out of the app instead, in a new tab.",
      icon: "The area's icon.",
      label: "One short word under the picture.",
      mark: "What needs the person there, read after the name: a small mark on the picture.",
      onClick: "Shows the area's pages.",
    },
  },
} satisfies ComponentDocs;
