import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Sidebar: {
    description:
      "The navigation of a site or an app with one area: the wordmark or a switcher at the head (`Sidebar.Brand`), search (`Sidebar.Search`) or a field that filters its pages (`Sidebar.Filter`) under it, and the pages in groups that fold (`Sidebar.Group`). The page people are on is brought into view. It can be hidden, resized or shown as icons alone; on a phone the frame opens it as a sheet.",
    props: {
      "aria-label": "Names the navigation for screen readers.",
      resizable: "Draggable right edge (232–280px), remembered.",
    },
  },
  "Sidebar.Provider": {
    description:
      "Holds the sidebar's state for everything inside it: whether it shows as a rail, is collapsed or peeks, and its width. Wrap the app frame in it once.",
    props: {
      children: "The app frame, and everything else that reads or changes the sidebar's state.",
      defaultRail: "Starts as a rail of icons instead of the full sidebar, until the person widens it.",
      hideBelow:
        "Hides the sidebar in windows narrower than this many pixels, until the person hides or shows it themselves. 0 keeps an app sidebar's panel beside the page in every window, for a picture of one.",
      shortcut: "Lets the [ key collapse and open the sidebar on screens 768px and wider, except while typing or in a dialog. On by default.",
      storageKey: "Remembers the rail, width, collapsed state and open groups in local storage under this key, so they survive a reload.",
    },
  },
} satisfies ComponentDocs;
