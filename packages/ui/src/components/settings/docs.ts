import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  SettingsGroup: {
    description:
      "The card around settings that belong together. Its rows are parted by hairlines, and what one chooses from stands under each other in one width.",
    props: {
      "aria-label": "The group's accessible name.",
      fields: "The width of the lists its rows choose from: the same for all of them, or `narrow` where every choice is one short word.",
      children: 'The rows of the group: `SettingsRow`s, a `RadioGroup` with `variant="cards"`, or `Checkbox`es with `variant="card"`, which share its surface.',
    },
  },
  SettingsRow: {
    description:
      "One setting: what it is called and what it does, and at the row's end what changes it, or a value one can only read. Where the row is narrow, as on a phone, a field takes a line of its own under the text, edge to edge; a button, a switch or a value keeps its place at the row's end. A screen reader hears the description with the control. A quiet button ends with its word on the row's edge. A field's ring is as quiet as that of the buttons around it until it is pointed at or typed in; a person who asks for more contrast gets the full ring at once.",
    props: {
      children: "What the row opens under its title, across the row: a form that edits it.",
      control:
        "What changes the setting: a Switch, a Select, Combobox or Input in `sm`, a button, a link. A list one chooses from takes the width its group gives it.",
      danger: "Marks a destructive setting.",
      description: "One sentence about the setting; it describes the control too.",
      href: "Makes the row a link to this address.",
      icon: "An 18px icon at the left, in secondary: no tile behind it.",
      id: "For the label of the control.",
      onClick: "Makes the row a button and is called when it is pressed.",
      title: "The setting's name.",
      value: "What is set, where it can only be read here: a date, a version, or what stands before the arrow of a row that leads on.",
    },
  },
} satisfies ComponentDocs;
