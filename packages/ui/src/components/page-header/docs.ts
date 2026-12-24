import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  PageHeader: {
    description:
      "The 52px header of a page: its title, pill tabs, actions. Beside the tabs, the title keeps its whole width and the tabs take the room that's left, scrolling when they need more; only a title that would leave them less than 160px is cut short. Whatever sits right above AppFrame.Body (this header, or a toolbar under it) shows a hairline at its foot while the content is scrolled under it, so the line separates only where something passes beneath. Under 1024px it is the page's one bar, 48px high: the menu button, the title at 16px over the place the page belongs to, and at most two actions. Its tabs stand in the page's AppFrame.Body then and scroll away with it.",
    props: {
      actions: "At most one ink button; the rest ghost or raised circles with tooltips.",
      icon: "An icon before the title.",
      place:
        "Under the title, 12px and quiet, in the bar of a small window: the project or area the page belongs to, which the sidebar says beside a wide one.",
      start:
        "Before everything: AppFrame.MenuButton, which opens the navigation under 1024px and shows beside a wide window only while its sidebar is collapsed; an editor puts its way back there instead.",
      tabs: "Pill tabs after the title.",
      title: "The page's title (17/600), alone: no label above it.",
    },
  },
} satisfies ComponentDocs;
