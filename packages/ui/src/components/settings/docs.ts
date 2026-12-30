import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  SettingsGroup: {
    description:
      "The card around settings that belong together. Its rows are parted by hairlines, and what one chooses from stands under each other in one width.",
    props: {
      "aria-label": "The group's accessible name.",
      fields: "The width of the lists its rows choose from: the same for all of them, or `narrow` where every choice is one short word.",
      children: 'The rows of the group: `SettingsRow`s, a `RadioGroup` with `variant="cards"`, or `Checkbox`es with `variant="card"`, which share its surface.',
      plain:
        "The rows without the card, on the page itself between hairlines, and a list to a screen reader: what happened so far, each row leading to more about it.",
    },
  },
  SettingsPanel: {
    description:
      "The group's card with free content, for the one thing a settings page is about: how it stands, what comes with it and what can be done. A line at its foot says what happens next.",
    props: {
      "aria-label": "The panel's accessible name.",
      children: "What the panel says, one part under the other.",
      foot: "The line at the foot, in small: what happens next at the left, a quiet action at the right.",
      padding: "`compact` for one line of text and buttons.",
      state:
        "A word for what the panel shows. When it changes, the panel may grow but never gets lower than it was, so what stands under it is never pulled up.",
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
      href: "Makes the row a link to this address. An outside address opens in a new tab, and the row ends with the mark for it.",
      icon: "An 18px icon at the left, in secondary: no tile behind it.",
      id: "For the label of the control.",
      onClick: "Makes the row a button and is called when it is pressed.",
      title: "The setting's name.",
      value: "What is set, where it can only be read here: a date, a version, or what stands before the arrow of a row that leads on.",
    },
  },
  VersionHead: {
    description:
      "The version a page is about, set large, with a line on how it stands. With `from`, the version that runs stands before it in grey, so the arrow says what an update changes.",
    props: {
      actions: "What can be done about it: one button, `primary` where it waits for a person.",
      children: "The line under the version, its parts between middots: a Status, a date, a TextAction.",
      from: "The version that runs, where an update leads from it to `version`.",
      label: 'What a screen reader hears instead of the two versions and the arrow: "3.0.4 to 3.1.0".',
      place: "`panel` in a SettingsPanel, `page` on the page itself.",
      version: "The version, or a Skeleton of shape `word` while it loads.",
    },
  },
  TextAction: {
    description:
      "Link's `standalone` for an action: medium text as large as the text around it, at the end of a line of facts (“Checked 2 min ago · Check now”). It steps back to 60% on hover.",
    props: {
      loading: "It is being done: a spinner stands after the words, which stay where they are, and another press does nothing.",
      quiet: "Link's `quiet` for an action that stands among such links: grey, underlined on hover.",
      trailingIcon: "An icon after the words, in tertiary: a chevron where it opens something.",
    },
  },
} satisfies ComponentDocs;
