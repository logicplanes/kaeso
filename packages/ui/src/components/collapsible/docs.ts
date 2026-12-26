import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Collapsible: {
    description:
      "Keeps what few people need out of sight until they ask for it: the options of a form, the details of an entry. Closed it is one line that says what is inside; open, one soft surface holds the title and its content together.",
    props: {
      children: "The content that shows when it is open. Code in it draws no surface of its own.",
      defaultOpen: "Whether it starts open, when the component keeps its own state.",
      flush:
        "For a part of a form: its arrow, its hint and its fields stand on the edges of the fields around it, and its surface reaches 12px beyond them on both sides. Needs that much room around the form, as a dialog has.",
      hint: "What is inside or chosen, in a few words, at the end of the row, such as “2 settings”. It gives way to the title when space is short.",
      keepMounted:
        "Whether closed content stays in the page (default), so that the browser's search finds and opens it, what was typed stays, and a field that is refused opens it. Turn it off for content that is heavy or loads something.",
      onOpenChange: "Called when it opens or closes, also when the browser's search or a refused field inside opens it.",
      open: "Whether it is open, when you control it.",
      title: "The heading that opens and closes it.",
    },
  },
} satisfies ComponentDocs;
