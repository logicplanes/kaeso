import type { ComponentDocs } from "@logicplanes/taso/parts";

export const docs = {
  DisplayOptions: {
    description: "How a list is shown, behind one button at the end of its bar: its view, order and density, and what each row shows.",
    props: {
      footer: "Buttons that stay at the foot of the options, such as one that puts everything back.",
      inline: "Draws the options open in their place, without the button.",
      properties:
        "What each item shows, as boxes to tick. `label` names them, such as “Columns” over a table; `hidden` names those that are ticked but have no room, as `onHiddenColumnsChange` of a `DataTable` gives them.",
      rows: "Rows of choices, such as grouping and ordering. Two plain choices stand beside each other, more open as a list.",
      toggles: "Switches, such as showing archived items.",
      trigger: "The look of the button that opens the options.",
      view: "A choice between views, such as list and board.",
    },
  },
} satisfies ComponentDocs;
