import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Checkbox: {
    description:
      "A box to tick with its words, all of which can be pressed: something to agree to, or one of several in a `CheckboxGroup`. On its own in a `Field` it takes the description, the error and whether it is off from there.",
    props: {
      "aria-describedby": "The ids of the elements that describe it.",
      "aria-label": "The accessible name, for when there is no visible label.",
      "aria-labelledby": "Names the box by other text, such as the first line of a row whose label holds more.",
      checked: "Whether it is checked, when you control it.",
      defaultChecked: "Whether it starts checked, when the component keeps its own state.",
      description: "One sentence of help under the label.",
      disabled: "Turns it off: it can't be used, and it looks dimmed.",
      disabledReason: "Why it is off, in full colour under its words. The keyboard still reaches it, so the reason is read with it.",
      id: "The id of the control, so a label elsewhere can point to it.",
      indeterminate: "Shows a dash: some, but not all, of a group is checked.",
      invalid: "Shows it as invalid; inside a `Field` with `error`, it is invalid on its own and reads the message with it.",
      label: "The label; the whole row becomes the target.",
      name: "The field name the value is sent under in a form.",
      onCheckedChange: "Called with the new state when it is checked or unchecked.",
      parent:
        "Makes it the select-all box of a `CheckboxGroup`: checked when every value in the group's `allValues` is, a dash when some are, and checking it checks them all.",
      readOnly: "Shows the value without letting people change it.",
      required: "Marks it as required in a form.",
      value: "The value sent with the form, and the value in a `CheckboxGroup`.",
      variant:
        'The box before its words, or a row of a `SettingsGroup` with the box at its end (`card`), as the rows of a `CheckboxGroup` with `variant="cards"` are. Outside of both it is a card of its own.',
    },
  },
  CheckboxGroup: {
    description:
      "Checkboxes that share one value, a list of the checked values. In a `Field` it takes the label, the description, the error and whether it is off from there.",
    props: {
      allValues: "Every value, so a parent checkbox can select all.",
      "aria-label": "The accessible name, for when there is no visible label.",
      "aria-labelledby": "The id of the element that names it, when its label is elsewhere on the page.",
      children: "The checkboxes.",
      defaultValue: "The checked values on first render.",
      disabled: "Turns off every checkbox in the group.",
      disabledReason: "Why all of them are off, in a line under them. The keyboard still reaches the boxes, and the reason is read with the group.",
      onValueChange: "Called with the checked values whenever one changes.",
      readOnly: "Shows what is checked without letting people change it: the words stay in full colour and nothing answers the pointer.",
      value: "The checked values, when you control them.",
      variant:
        "A list, each box before its words, or the rows of one card with the box at their end (`cards`), for options that need a sentence each. In a `SettingsGroup` they share its card.",
    },
  },
} satisfies ComponentDocs;
