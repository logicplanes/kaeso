import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  CommandPalette: {
    description:
      "Search everything and do it from the keyboard, with ⌘K or Ctrl+K. It opens in the middle of the window and keeps one height, so nothing moves while someone types. A search finds what stands on nested pages, too, forgives typing mistakes and marks the letters it found; the group with the best hit comes first. Escape closes; on a nested page it clears the search, then goes back a page. ⌘K does nothing while another dialog is open.",
    props: {
      counts: "Shows how many each group has beside its caption. Off by default.",
      defaultQuery: "Start with this query (documentation).",
      elsewhere: "Where a search can go on, such as another site's search: rows under what it found, and in its place when it found nothing.",
      emptyText: 'Defaults to "No results for “claude”" (naming the query) in the provider\'s language.',
      filter: "Filters and orders the items by the query (default true); false shows them as given, for a search that ranks its own results.",
      groups:
        "The commands, in groups with a heading each. An item's `hint` says where it belongs, `keywords` what else people call it, `leading` draws a mark in place of its `icon`, `action` names what Enter does with it, and `children` open a page of their own.",
      hotkey: "Open with ⌘K / Ctrl+K anywhere (default true).",
      inline: "Render without a portal, for documentation and state matrices.",
      keyHints: "The line at the foot that says what Enter does with the chosen row and what Escape does (default true).",
      onOpenChange: "Called when it opens or closes.",
      onQueryChange: "Called as the query changes, for groups that load; `loading` on a group shows a quiet line of progress.",
      open: "Whether it is open, when you control it.",
      placeholder: 'Defaults to "Search or run a command" in the provider\'s language.',
      query: "The query in the field, when you control it; keep it in sync through onQueryChange.",
    },
  },
} satisfies ComponentDocs;
