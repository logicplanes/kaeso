import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  AppFrame: {
    description:
      "The frame every page of an app stands in: the navigation on a quiet ground and beside it the page, on a panel that scrolls by itself. Where no sidebar stands beside the page, the page's own `PageHeader` is the one bar and its menu button opens the navigation over the page; the frame draws a bar itself only for a page without one. An `AppSidebar` stands beside the page everywhere but on a phone, any other sidebar from 768px on, or from 1024px in a frame that is only a part of the page (`fill` `parent`). The navigation over the page closes when a link in it is followed, when an item of a switcher's menu is chosen, and when a control marked `data-leaves-navigation` is pressed, such as a search button that opens a palette. Its code loads once the page is idle or with the first tap, and a tap after a failed download loads it again. The keys that scroll reach the page wherever nothing in it has the focus. On paper the page stands alone.",
    props: {
      brandHref: "Where the phone bar's wordmark links to (the app's home), as `Sidebar.Brand`'s `href`; without it the wordmark is not a link.",
      brandLabel: "The accessible name of the phone bar's wordmark (default \"Kaeso\"), as `Sidebar.Brand`'s `label`.",
      children: "The page, in the content panel.",
      corner: "A bottom-right status area. Unused by default.",
      fill: "`screen` fills the viewport (default); `parent` fills its container (previews, embedded tools).",
      phoneLead:
        "What stands at the left of the phone bar in the wordmark's place: the same switcher or back link as `Sidebar.Brand`'s `lead`, so the place the app is in is one tap away; it fits its content, a long name ends in an ellipsis before the buttons, and a switcher's menu opens below it. Given, it takes the wordmark's place even where it shows nothing, so leave it out where the bar should keep the wordmark.",
      phoneActions: "Icon buttons in the phone bar before the navigation toggle, such as search, so it is one tap away; pass `tooltip={false}` to each.",
      phoneScreen: "The navigation fills the screen of a phone, as a `PhoneNav` the sidebar draws there, and is built once the page is idle.",
      sidebar: "The `Sidebar` or `AppSidebar`. In the phone's navigation, where `useInNavigationSheet()` is true, it may draw a `PhoneNav` instead.",
      wordmark:
        "`false` leaves the wordmark out of the phone bar, as the console does, so only the actions and the navigation toggle stand at its end; on by default, as on the documentation sites.",
    },
    deprecated: {
      band: "A row above the page for a desktop app's window. The next minor release removes it; the page's own header is the window's title bar now.",
      bandStart: "How far from the window's left edge the content of `band` starts. The next minor release removes it with `band`.",
    },
  },
  "AppFrame.Body": {
    description:
      "What a page shows under its header, scrolling in the panel. While it is scrolled, a hairline shows at the foot of the band right above it. Lists, tables, logs and dashboards stand in it; a settings page or a form takes `AppFrame.Settings`.",
    props: {
      padding:
        "The room around the content: `none` for a list or table that brings its own (default), `list` for one right under a header, `page` for sections and charts, `cards` for an overview whose first card starts close under the header.",
      top: "A bar over the content, such as a `Toolbar`. Beside a sidebar it stands still; without one it scrolls away with the content, as the header's tabs do.",
    },
  },
  "AppFrame.Settings": {
    description:
      "A settings page or a form: its title, its action and its sections in one column in the middle of the panel. Without a sidebar beside the page, title and action stand in the page's bar and the column fills the panel; on a phone its lists run from edge to edge.",
    props: {
      title: "The page's name, its only h1.",
      place:
        "What the page belongs to, such as the organization: a small line under the title where the title stands in the bar, and quietly beside it everywhere else.",
      actions: "The one thing the page is for doing, on the title's line. What adds to a list stands over that list instead (`FilterRow`, `Section`).",
    },
    deprecated: {
      description:
        "A sentence under the title. The next minor release removes it; begin with the content, and say what someone needs to know beside the section it is about or in the empty state.",
    },
  },
  "AppFrame.MenuButton": {
    description:
      "Opens the navigation where it doesn't stand beside the page, and brings a hidden one back; otherwise it isn't there. It is a page header's `start`.",
    props: {
      floating:
        "For a page without a header, such as an article: as the body's first child it stands at the panel's top corner, takes no room, and stays while the page scrolls.",
    },
  },
} satisfies ComponentDocs;
