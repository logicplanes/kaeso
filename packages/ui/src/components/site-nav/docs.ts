import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  SiteNav: {
    description:
      "The menu of a site with many pages on a phone, such as its documentation: a field that finds a page by its name in place, a few pages first, then the others in families that fold, with the one of the current page open. It fills the screen, in an `AppFrame` with `phoneScreen`.",
    props: {
      "aria-label": "Names the navigation for screen readers.",
      brandHref: "Where the wordmark leads, as `Sidebar.Brand`'s `href`; without it the wordmark is not a link.",
      brandLabel: "The accessible name of the wordmark, as `Sidebar.Brand`'s `label`.",
      current: "The `id` of the page one is on.",
      families:
        "The pages. A family without a `title` always shows its pages; the others fold. A page that is `tucked` is only shown where the search finds it.",
      foot: "At the foot, in one line: the theme and the language.",
      pages: "How the pages stand in their families: `names` side by side, `titles` under each other.",
      search: "What the search field finds, in a few words. It is shown while the field is empty.",
      storageKey: "Keeps which families are open and how far the list is scrolled until the browser's tab is closed, under this name.",
    },
  },
} satisfies ComponentDocs;
