import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  PhoneNavPending: {
    description: "What a phone's navigation shows while its `PhoneNav` loads or after it couldn't be loaded: the button that closes it, and rows that load.",
    props: {
      "aria-label": "Names the navigation for screen readers, as the menu's own.",
      children: "Why there is no menu, once it couldn't be loaded. Rows that load stand there until then.",
    },
  },
} satisfies ComponentDocs;
