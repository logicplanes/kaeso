import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Tooltip: {
    description:
      "What a control is called, a value in full or why something is off: a word or a sentence on a dark plate in both themes, so it never reads as another control. It comes when the pointer rests on its trigger and with the keyboard's focus. On a trigger that does nothing when pressed, such as a badge, a cut text or a control that is off with a reason, a press opens it at once, so a finger can read it too; a control that is on does what it is for instead, so never put there what is said nowhere else. When it says more than the control's name, it is also the control's accessible description.",
    props: {
      children: "The trigger: a single element that accepts a ref.",
      content: "What the tooltip says. Keep it to the control's name or one short sentence; what is longer than twelve lines is cut.",
      defaultOpen: "Whether it starts open, when the component keeps its own state.",
      delay: "How long the pointer has to rest before it opens, in milliseconds.",
      disabled: "Never shows the tooltip.",
      onOpenChange: "Called when it opens or closes.",
      open: "Whether it is open, when you control it.",
      shortcut: 'A shortcut shown after the text: `["mod", "k"]` or `[["g"], ["m"]]`.',
      side: "The side it opens on; the other one where there is no room.",
      sideOffset: "Distance from the trigger in px.",
    },
    deprecated: {
      shape: "Leave it out: a tooltip takes its shape from its text. The next minor release removes it.",
    },
  },
  TooltipSurface: {
    description: "The plate of a tooltip as a part of the page, for documentation and pictures of an interface. In an app, use `Tooltip`.",
    props: {
      children: "What the tooltip says.",
      shortcut: 'A shortcut shown after the text: `["mod", "k"]` or `[["g"], ["m"]]`.',
    },
  },
  TooltipProvider: {
    description: "Tooltips open once the pointer has rested on a control for 500ms, and instantly when moving between tooltipped siblings.",
    props: {
      children: "The app, so every tooltip shares one delay.",
      delay: "How long the pointer has to rest before the first tooltip opens, in milliseconds.",
    },
  },
} satisfies ComponentDocs;
