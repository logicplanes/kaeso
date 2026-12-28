import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Menu: {
    description:
      "What can be done with one thing, or a few choices, behind one button. Labels stand on one column (an item without an icon lines up with those that have one); room parts groups, and an item that can't be taken back (`variant=\"danger\"`) stands apart from the one before it by itself. An item's shortcut and hint describe it rather than name it. Checkbox and radio items show a check when chosen; the group's label says whether it takes one or several. A long list fades where it goes on; past about ten entries `SearchMenu` finds them.",
    props: {
      children: "The trigger and the menu's content: `Menu.Trigger` and `Menu.Content`.",
      defaultOpen: "Whether it starts open, when the component keeps its own state.",
      inline: "Stands open in its place, for documentation and state matrices.",
      modal: "Blocks the rest of the page while the menu is open.",
      onOpenChange:
        "Called when it opens or closes, with why: `item-press` when a chosen item closed it, `escape-key`, `outside-press` or `trigger-press` otherwise.",
      open: "Whether it is open, when you control it.",
      openOn:
        "`context` opens it with a right click, a long press or the context-menu key anywhere on `Menu.Trigger`'s element, at the pointer, instead of by a press (`press`, the default). An element with nothing focusable in it becomes a focus stop, so the keyboard reaches the menu, and the focus returns to it. Everything in such a menu can be done in another way too.",
    },
  },
} satisfies ComponentDocs;
