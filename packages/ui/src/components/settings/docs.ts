import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  SettingsGroup: {
    description:
      "A group of settings rows on one cut plate: raised, 12px corners and a hairline ring, no shadow. Rows are divided by hairlines across the whole plate, as the checkbox and radio cards it holds are.",
    props: {
      "aria-label": "The group's accessible name.",
      children: 'The rows of the group: `SettingsRow`s, a `RadioGroup` with `variant="cards"`, or `Checkbox`es with `variant="card"`, which share its surface.',
    },
  },
  SettingsRow: {
    description:
      "One setting: title 14/500 and description 13 on the left, the control on the right; 48px with a title alone, 60px with a description. The row is its own size container: narrower than 480px inside its padding (the `settings-row` container size, a phone), a field takes a line of its own under the text, edge to edge, and a button, a select or a switch keeps its place at the row's end while the text keeps 160px beside it. A ghost or quiet button that ends the control keeps its label on the row's edge, where an outlined button's ring ends; under the text it starts on the text's edge. A field or a select is ringed as quietly as the buttons beside it until it is pointed at or typed in; a person who asks for more contrast gets the full ring at once.",
    props: {
      children: "What the row opens under its title, across the row: a form that edits it.",
      control: "The control on the right: Select sm, Switch, a ghost button, a link with ↗.",
      danger: "Marks a destructive setting.",
      description: "One sentence about the setting.",
      href: "Makes the row a link to this address.",
      icon: "An 18px icon at the left, in secondary: no tile behind it.",
      id: "For the label of the control.",
      onClick: "Makes the row a button and is called when it is pressed.",
      title: "The setting's name.",
      value: "A value in secondary before a chevron: makes the row a navigation row.",
    },
  },
} satisfies ComponentDocs;
