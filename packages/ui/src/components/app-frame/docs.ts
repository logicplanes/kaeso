import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  AppFrame: {
    description:
      "The page frame of an app: a skip link to the content, the sidebar on the frame's quiet ground and the content on a panel set 8px inside it, and, where no sidebar stands beside the page, one bar, the page's own `PageHeader`, whose menu button opens the navigation; the frame draws a bar itself only for a page without one and for a desktop app's `band`. An `AppSidebar` stands beside the page in every window and on every screen but a phone's (a finger, and a screen narrower than 640px or lower than 480px); any other sidebar needs 768px, or 1024px in a frame that is only a part of the page (`fill` `parent`). `AppFrame.Body` takes in the header's tabs there, and what a page gives it as `top`, such as a Toolbar: beside a sidebar that stands still above the content, without one it scrolls away with it. `AppFrame.Body` draws a hairline at the foot of the band right above it (the page header or a toolbar) while its content is scrolled under that band. The navigation sheet's code loads once the page is idle or on the first tap; after a failed download the next tap or hover loads it again from a fresh address. Chromium and WebKit keep a failed download of a chunk the sheet shares with the rest of the app until the page is reloaded. The sheet closes when a link in it or in a switcher's menu is followed, when a switcher's item is chosen, and when a control marked `data-leaves-navigation` is pressed, such as a search button that opens a palette over the page. `AppFrame.Settings` is a settings page or a form: its title, actions and sections in one 760px column centred in the panel beside the sidebar, open or collapsed, so the page keeps one left edge inside the column; without a sidebar its title and actions stand in the page's bar, `place` under the title, and the column fills the panel on its gutter; on a phone its lists run from edge to edge. Its `description` is deprecated: the next minor release removes it. Begin the page with its content, and say what someone needs to know beside the section it is about or in the empty state. Lists, tables, logs and dashboards fill the panel with `PageHeader` and `AppFrame.Body`.",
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
} satisfies ComponentDocs;
