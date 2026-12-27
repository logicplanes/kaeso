import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Select: {
    description:
      "One of several known answers, or some of them: a role, a period, a region. Typing jumps to an option; for a long list one searches, use Combobox.",
    props: {
      appearance: "A field (`default`), words that open a list, inside a row (`ghost`), or the same in full text colour, as the head of a column (`header`).",
      "aria-label": "The accessible name, for when there is no visible label.",
      defaultValue: "The value on first render, when the component keeps its own value.",
      description: "One sentence of help under the control.",
      disabled: "Turns it off: it can't be used, and it looks dimmed.",
      disabledReason: "Why it is disabled: shown under the label when there is one, or else as a tooltip; it stays focusable so people can read it.",
      fullWidth: "Width of the trigger follows its content (default) or fills the container.",
      icon: "Leading icon in the trigger.",
      id: "The id of the control, so a label elsewhere can point to it.",
      invalid: "Shows it as invalid; pair it with a message that says what to fix.",
      label: "The visible label.",
      layout: "The label above the control (`vertical`) or beside it (`horizontal`).",
      loading:
        "While the choice is being saved: it keeps its look and the focus and doesn't open, and a spinner takes the arrow's place once saving takes 300ms. `quiet` while something else is being saved that it has to wait for: no spinner.",
      multiple: "Allows choosing more than one option; `value` is then a list.",
      name: "The field name the value is sent under in a form.",
      onOpenChange: "Called when the list opens or closes.",
      onValueChange: "Called with the chosen value, or the list of values with `multiple`.",
      open: "Whether the list is open, when you control it.",
      optional: "Adds “Optional” to the label, for forms where most fields are required.",
      options: "The options to choose from: value, label, a sentence under it, an icon, or as `leading` a picture that also stands on the field, a group.",
      placeholder: 'Defaults to "Not set" in the provider\'s language.',
      readOnly: "Shows the value without letting people change it: it keeps its full colour, can be copied and has no arrow.",
      required: "Marks it as required in a form.",
      size: "The height of the field: `sm` in a toolbar or a row, `md` in a form, `xl` on a sign-in page. `lg` stays for older code only.",
      value: "The chosen value, or a list of values with `multiple`, when you control it.",
      error: "The error message, shown under the control in the danger color; it marks the control invalid and is read out with its description.",
    },
  },
} satisfies ComponentDocs;
