import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  SearchMenu: {
    description:
      "A menu for more than about ten entries: they stand in groups under a search that has the focus from the start, and Enter takes the first match. Its rows choose something, so none is dangerous, checked or a link; that is what `Menu` is for.",
    props: {
      align: "Which edge of the button it lines up with, when there is room.",
      emptyText: "What it says when nothing matches the search.",
      groups: "The entries, in groups with a label each. `keywords` are other words that find an entry, `hint` is a quiet word at its row's end.",
      inline: "Stands open in its place, for documentation and state matrices.",
      loading: "Whether its entries are still on their way; it says so instead of `emptyText`.",
      onOpenChange: "Called when it opens or closes, such as to fetch the entries only then.",
      onSelect: "Called with the chosen entry's value; the menu closes by itself.",
      placeholder: "What the empty search says, such as “Find a filter”. It names the search too.",
      title: "What it is, in a few words: its name for a screen reader, and its heading on a phone.",
      trigger: "The button that opens it.",
    },
  },
} satisfies ComponentDocs;
