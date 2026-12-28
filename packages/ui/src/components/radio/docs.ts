import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Radio: {
    description: "One option of a `RadioGroup`, with its label and, where the name isn't enough, a sentence. The whole of it can be pressed.",
    props: {
      "aria-describedby": "The ids of the elements that describe it.",
      "aria-label": "The accessible name, for when there is no visible label.",
      "aria-labelledby": "Names the circle by other text, such as the first line of a row whose label holds more.",
      description: "One sentence of help under the label.",
      disabled: "Turns it off: it can't be used, and it looks dimmed.",
      disabledReason: "Why it is off, in full colour under its words.",
      id: "The id of the control, so a label elsewhere can point to it.",
      label: "The visible label.",
      value: "The value this option stands for.",
    },
  },
  RadioGroup: {
    description:
      "The options one is chosen of; the arrow keys move between them and choose. In a `Field` it takes the label, the description, the error and whether it is off from there.",
    props: {
      "aria-label": "The accessible name, for when there is no visible label.",
      "aria-labelledby": "The id of the element that names it, when its label is elsewhere on the page.",
      children: "The radios, one per option.",
      defaultValue: "The chosen option on first render.",
      disabled: "Turns off every radio.",
      disabledReason: "Why all of them are off, in a line under them. The keyboard still reaches the group, so the reason is read with it.",
      name: "The field name the value is sent under in a form.",
      onValueChange: "Called with the chosen option.",
      orientation: "Lays the items out in a row (`horizontal`) or a column (`vertical`).",
      readOnly: "Shows what is chosen without letting people change it: the words stay in full colour and can be marked, and nothing answers the pointer.",
      value: "The chosen option, when you control it.",
      variant:
        "A list, each circle before its words, or the rows of one card with the circle at their end (`cards`), for choices that need a sentence each. In a `SettingsGroup` they share its card.",
    },
  },
} satisfies ComponentDocs;
