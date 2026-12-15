import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Sidebar: {
    description:
      'The app\'s navigation: the wordmark or the switcher of the place the app is in, with its own actions beside it (`Sidebar.Action`) or search under it (`Sidebar.Search`) or a field that filters its links (`Sidebar.Filter`); the first destinations as pills (`Sidebar.Primary`), groups of 32px links on one alignment line, and a foot with a usage ring (`SidebarMeter`), links and the person (`Sidebar.Switcher variant="person"`); collapsible and resizable.',
    props: {
      "aria-label": "Defines a string value that labels the current element.",
      resizable: "Draggable right edge (232–280px), remembered.",
    },
  },
  SidebarMeter: {
    description:
      "One compact row at a sidebar's foot for a share of a limit, such as the month's spend against its budget: a 32px row on a hairline plate with a 16px ring, what it measures and the percentage. The ring turns amber from 80% and red at 100%. A module of its own, so an app can load it after the first page.",
    props: {
      value: "The share used, from 0 to 1; 1 and more is over the limit.",
      label: 'What it measures, such as "December budget".',
      valueLabel: 'The share as shown, such as "36%".',
      valueText: 'The share as a screen reader says it, with the amounts, such as "36%, $32.40 of $90.00"; also its tooltip.',
      href: "Where the row leads, such as the limits page; without it the row is not a link.",
    },
  },
  "Sidebar.Provider": {
    description:
      "Holds the sidebar's state for everything inside it: whether it shows as a rail, is collapsed or peeks, and its width. Wrap the app frame in it once.",
    props: {
      children: "The app frame, and everything else that reads or changes the sidebar's state.",
      defaultRail: "Starts as a rail of icons instead of the full sidebar, until the person widens it.",
      shortcut: "Lets the [ key collapse and open the sidebar on screens 1024px and wider, except while typing or in a dialog. On by default.",
      storageKey: "Remembers the rail, width, collapsed state and open groups in local storage under this key, so they survive a reload.",
    },
  },
} satisfies ComponentDocs;
