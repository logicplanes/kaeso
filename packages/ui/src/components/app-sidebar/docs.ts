import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  AppSidebar: {
    description:
      "The app's navigation on a desktop, in two tiers; documentation sites keep `Sidebar`. A 48px rail of the app's areas is always there (`AppSidebar.Rail`): the place on top (`AppSidebar.RailSwitcher`), the areas as 32px squares 38px apart (`AppSidebar.RailItem`), help, a meter (`AppSidebarMeter`) and the person at the foot. Beside it the panel of the area shown: its title row with a quiet menu and the round button that creates (`AppSidebar.Title`, `AppSidebar.TitleButton`), then one 28px row for every destination (`AppSidebar.Item`), filled across its width when current; unlabelled rows first, then sections with a muted name (`AppSidebar.Group`) and rows that hold rows (`AppSidebar.Branch`), every fold remembered and opened around the current page, the whole walked as a tree with the arrow keys. Pressing the current area, the edge or [ hides the panel; the rail stays. On a phone both tiers stand side by side in the navigation sheet.",
    props: {
      rail: "The rail beside the panel, as an `AppSidebar.Rail`.",
      resizable: "The panel's draggable right edge (232–280px), remembered; a double-click sets it back to 248px.",
      "aria-label": "Defines a string value that labels the current element.",
    },
  },
  AppSidebarMeter: {
    description:
      "A share of a limit in the app sidebar's rail, such as the month's spend against its budget: a 16px ring in a 32px circle, what it measures and the share in its tooltip, the amounts for screen readers. The ring turns amber from 80% and red at 100%. A module of its own, so an app can load it after the first page.",
    props: {
      value: "The share used, from 0 to 1; 1 and more is over the limit.",
      label: 'What it measures, such as "December budget".',
      valueLabel: 'The share as shown in the tooltip, such as "36%".',
      valueText: 'The share as a screen reader says it, with the amounts, such as "36%, $32.40 of $90.00".',
      href: "Where it leads, such as the limits page; without it the ring is not a link.",
    },
  },
} satisfies ComponentDocs;
