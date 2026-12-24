import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  WindowTabs: {
    description:
      "Deprecated: the next minor release removes it. The tabs of a desktop app window's pages on its title band, each as wide as the others, with + right after them and a menu of every tab when they don't all fit.",
    props: {
      "aria-label": "The tab row's accessible name; Tabs by default.",
      current: "The id of the tab in front.",
      layout: "The row of a wide window, or only the tab in front for a narrow one.",
      onClose: "Called with a tab's id when its × is pressed, it is middle-clicked or Close tab is chosen.",
      onCloseOthers: "Called with a tab's id from its menu, to close every other tab; leave it out to drop the item.",
      onCopyLink: "Called with a tab's id from its menu, to copy its page's address; leave it out to drop the item.",
      onDuplicate: "Called with a tab's id from its menu, to open the same page in a new tab; leave it out to drop the item.",
      onMove: "Called with a dragged tab's id and its new place in the row, counted without it; leave it out to keep the order fixed.",
      onNew: "Called when + is pressed.",
      onSelect: "Called with the id of the tab chosen with the pointer, the arrow keys or the menu.",
      tabs: "The tabs in their order: an id, the page's title, its icon from the navigation and whether it is working.",
    },
  },
} satisfies ComponentDocs;
