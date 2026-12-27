import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  PageHeader: {
    description:
      "The line at the top of a page: its title, its views as pill tabs, its actions at the end. The title stays whole while the tabs still have room, then it is cut short; it never disappears, and tabs that don't fit scroll. Whatever sits right above AppFrame.Body (this header, or a toolbar under it) shows a hairline at its foot while the content is scrolled under it. Where no sidebar stands beside the page it is the page's one bar: the menu button or the way back, the title over the place the page belongs to, and at most two actions. Its tabs stand in the page's AppFrame.Body then and scroll away with it.",
    props: {
      actions:
        'At most one primary `Button`, last. Beside it the others are quiet (`variant="ghost"`), words first and icons after them; without it they keep their ring. Give buttons `size="sm"`.',
      icon: "An icon before the title. The next minor release removes it; the page's entry in the sidebar shows its icon.",
      place:
        "Under the title, 12px and quiet, in the bar of a page without a sidebar beside it, as on a phone: the project or area the page belongs to, which a sidebar says itself.",
      start:
        "Before everything: `AppFrame.MenuButton`, which opens the navigation where no sidebar stands beside the page, and shows beside one only while it is collapsed; on a page that another one opened, `AppFrame.BackButton`. A header that starts with either is the page's one bar where there is no sidebar, and the frame leaves out its own with `phoneLead` and `phoneActions`.",
      tabs: "The page's views after the title, as pill tabs. A tab that opens a list of its own says how many it holds (`count`); one that narrows the same list doesn't.",
      title: "The page's name, alone: no label above it.",
    },
  },
} satisfies ComponentDocs;
