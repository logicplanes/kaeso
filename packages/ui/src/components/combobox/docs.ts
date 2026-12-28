import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Combobox: {
    description:
      "One or several out of a list one searches by typing. It searches everything a row says, with or without accents and in any order, the best match first, and shows the first 100 with how many more there are. A press on a chosen name marks it, so what is typed next takes its place; leaving the field without choosing brings it back. In a form an empty field shows a magnifier, and a chosen option its own picture; at the end of a settings row the list ends on the row's edge. A value that is cut off is said whole on hover and focus.",
    props: {
      "aria-label": "The accessible name, for when there is no visible label.",
      defaultValue: "The value on first render, when the component keeps its own value.",
      description: "One sentence of help under the control.",
      busy: "While what was chosen is being saved: it keeps its look, its value and the focus, and doesn't open. After 300ms a spinner takes the arrow's place; `quiet` leaves it out, for one that only waits while something else is saved.",
      clearable:
        "One choice only: once something is chosen, a cross in the arrow's place takes it back, for a filter or a field that may stay empty. On by itself with `optional`.",
      disabled: "Turns it off: it can't be used, and it looks dimmed.",
      disabledReason: "Why it is off: under the label, or as a tooltip where there is none; it stays in the tab order.",
      emptyText: 'What the empty list says: "No models match". Defaults to "No matches for" and the typed text, in the provider\'s language.',
      freeText: "Any text is the value, and the options only suggest: choosing one writes its `value` into the field. Not with `multiple`.",
      id: "The id of the control, so a label elsewhere can point to it.",
      invalid: "Shows it as invalid; pair it with a message that says what to fix.",
      label: "The visible label.",
      layout: "The label above the control (`vertical`) or beside it (`horizontal`).",
      leadingIcon: "An icon at the start of the input, in place of the magnifier.",
      loading: "Shows a quiet progress line at the top of the list (async results) once loading takes 300ms; with reduced motion, only the words.",
      multiple: "Allows choosing more than one option; `value` is then a list.",
      name: "The field name the value is sent under in a form.",
      createLabel: "The words of the offer to add what was typed; `Add “…”` by default.",
      onCreate: 'Offers "Add “…”" when nothing matches exactly.',
      onInputValueChange:
        "Called with the text typed into the input, and with an empty string once a pick clears the search, so a server search lists every option again.",
      onValueChange: "Called with the chosen value, the list of values with `multiple`, or the text with `freeText`.",
      readOnly: "Can be read, selected and copied, not changed: no arrow, and no crosses on the chips.",
      searchDelay: "Milliseconds of quiet typing before `onInputValueChange` is called, so a server search runs once per pause, not per keystroke.",
      optional: "Adds “Optional” to the label, for forms where most fields are required.",
      options:
        "The options to choose from: a label, and optionally a description under it, a short meta value on the row's end (such as a time zone's offset), and a leading icon or element.",
      placeholder: "Text shown while there is no value.",
      required: "Marks it as required in a form.",
      size: "The height of the input.",
      value: "The chosen value, a list of values with `multiple`, or the text with `freeText`, when you control it.",
      error: "The error message, shown under the control in the danger color; it marks the control invalid and is read out with its description.",
    },
  },
} satisfies ComponentDocs;
