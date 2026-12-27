import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Popover: {
    description:
      "A few settings or a small form beside the button that opens them. Its content takes a `title` (or an `aria-label`, where the content says by itself what it is), which names it, a `width`, and a `footer` for its buttons. Title and footer stay in sight while the content between them scrolls. It is never larger than the screen, and on a phone it is a sheet at the screen's foot. A list to choose from is a `Menu` or a `SearchMenu` instead.",
    props: {
      children: "The trigger and the content: `Popover.Trigger` and `Popover.Content`.",
      defaultOpen: "Whether it starts open, when the component keeps its own state.",
      inline: "Stands open in its place, for documentation and state matrices.",
      onOpenChange: "Called when it opens or closes.",
      open: "Whether it is open, when you control it.",
      trapFocus:
        "For a popover that holds a form: the focus starts in its first field and stays inside, and a button that closes it stands beside the title, which it needs.",
    },
  },
} satisfies ComponentDocs;
