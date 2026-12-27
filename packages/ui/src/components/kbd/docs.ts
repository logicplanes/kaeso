import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Kbd: {
    description:
      "A key, or with `keys` a whole shortcut: `⌘ K` on a Mac and `Ctrl K` elsewhere, or keys one after the other such as `G then L`. A key also goes by the name a browser gives it, such as `Escape`. A filled cap where it stands on a page, in a field or in a button; letters alone (`plain`) in a menu, a tooltip or the search window.",
    props: {
      children: "A key name (`mod`, `shift`, `k`, `enter`) or any text, for one key.",
      keys: 'A whole shortcut instead of one key. Chords are arrays pressed together, and the outer list is pressed in order: `[["g"], ["l"]]` is G then L.',
      tone: "Where it stands: on a page or in a field (`default`), in a button or on ink, in the color of the words beside it (`inherit`), or without a cap beside a label, as in a menu or a tooltip (`plain`). `onInk` is deprecated: the next minor release removes it.",
    },
  },
} satisfies ComponentDocs;
