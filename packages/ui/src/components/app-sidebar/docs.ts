import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  AppSidebar: {
    description:
      "An app's navigation in two parts: a 52px rail of the app's areas that always stays, and beside it the panel of the area shown, one card with the page. Hiding it hides only the panel. In a window under 960px the panel only ever comes over the page, from the page's button, `[` or a press on an area, and the choice made in a wider one stays. On a phone the frame opens a menu in its place.",
    props: {
      "aria-label": "Names the navigation for screen readers.",
      area: "The area the page is in, by the `area` of its item in the rail: marked there, and pressing it hides or shows the panel.",
      page: "The address of the page on screen. When it changes, a panel that lies over the page goes, whatever led there.",
      panel: "The panel of an area: its `AppSidebar.Title`, then `AppSidebar.Content`. It is asked for the area the pointer rests on, too.",
      rail: "The app's areas, as an `AppSidebar.Rail`.",
      resizable: "Draggable right edge (232–280px), remembered.",
    },
  },
} satisfies ComponentDocs;
