import type { ComponentDocs } from "@logicplanes/taso/parts";

export const docs = {
  PhoneNavPending: {
    description: "What a phone's navigation shows while its `PhoneNav` loads or after it couldn't be loaded: the button that closes it, and rows that load.",
    props: {
      "aria-label": "Names the navigation for screen readers, as the menu's own.",
      brandHref: "In the place of a `SiteNav`: where its wordmark leads. The line on top is then a site's, with the wordmark first and the cross at its end.",
      brandLabel: "The accessible name of that wordmark, as `SiteNav`'s.",
      children: "Why there is no menu, once it couldn't be loaded. Rows that load stand there until then.",
    },
  },
} satisfies ComponentDocs;
