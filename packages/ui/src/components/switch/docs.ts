import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Switch: {
    description:
      "Turns one thing on or off. Off it is hollow, as an empty box; on it is filled with ink. With a label the whole line can be pressed. In a `Field` without a label of its own it takes the field's.",
    props: {
      "aria-label": "The accessible name, for when there is no visible label.",
      "aria-labelledby": "The id of the element that names it, when its label is elsewhere on the page.",
      checked: "Whether it is checked, when you control it.",
      defaultChecked: "Whether it starts checked, when the component keeps its own state.",
      description: "One sentence of help under the label.",
      disabled: "Turns it off: it can't be used, and it looks dimmed.",
      disabledReason: "Why it is disabled: shown under the label when there is one, and as a tooltip; it stays focusable so people can read it.",
      error: "What is wrong with it, under the label; the track gets a red ring.",
      id: "The id of the control, so a label elsewhere can point to it.",
      label: "The switch's label.",
      loading: "Shows that the change is being saved: it ignores clicks at once, and a spinner shows in the track once saving takes 300ms.",
      name: "The field name the value is sent under in a form.",
      onCheckedChange: "Called with the new state when it is checked or unchecked.",
      readOnly: "Shows the value without letting people change it: the thumb stands on or off in a plain track.",
      saving:
        "The state that is being saved, while `checked` still says what is set. The thumb goes there at once and the track turns grey, neither on nor off, until `checked` follows; without it again, the thumb goes back. It ignores clicks meanwhile, and a spinner shows once saving takes 300ms.",
      size: "The switch's size: `sm` in a bar or a table's row, `md` elsewhere; `lg` is for older code only.",
    },
  },
} satisfies ComponentDocs;
