import type { ComponentDocs } from "../../component-docs.js";

const CLEARABLE = "Once something is chosen, a cross at the end takes it back, for a filter or a field that may stay empty. On by itself with `optional`.";
const DISABLED_REASON = "Why it is off: under the label, or as a tooltip where there is none; it stays in the tab order.";
const FULL_WIDTH = "Fills its container, as the other fields of a form do; without it, it is as wide as what it shows.";
const READ_ONLY = "Can be read, selected and copied, not changed.";

export const docs = {
  DatePicker: {
    description: "A day: a field that shows it, with a calendar and a line to type it into (2026-10-12, 12.10.2026, 12 Oct 2026).",
    props: {
      "aria-label":
        'What the trigger is for when there is no `label`: "Expires". The trigger is named by what it shows (the date, or the placeholder) and reads this as its description.',
      "aria-labelledby": "Names the trigger by the elements with these ids, followed by what it shows.",
      clearable: CLEARABLE,
      defaultValue: "The chosen day on first render.",
      description: "One sentence of help under the control.",
      disabled: "Turns it off: it can't be used, and it looks dimmed.",
      disabledReason: DISABLED_REASON,
      disabledDays: "Returns `true` for days that can't be chosen.",
      fullWidth: FULL_WIDTH,
      id: "The id of the control, so a label elsewhere can point to it.",
      label: "The visible label.",
      layout: "The label above the control (`vertical`) or beside it (`horizontal`).",
      onValueChange: "Called with the chosen day, or `null` when it is cleared.",
      optional: "Adds “Optional” to the label, for forms where most fields are required.",
      placeholder: 'Shown without a date. Defaults to "Choose a date" ("Choose a date range" for a range) in the provider\'s language.',
      readOnly: READ_ONLY,
      required: "Marks it as required in a form.",
      size: "The height of the field.",
      value: "The chosen day, when you control it.",
      weekStartsOn: "The first day of the week, from 0 (Sunday) to 6 (Saturday); Monday by default.",
      error: "The error message, shown under the control in the danger color; it marks the control invalid and is read out with its description.",
    },
  },
  DateRangePicker: {
    description:
      'A period: a field that shows its days ("1 Oct – 12 Oct") or its preset\'s name ("Last 30 days"). A preset applies at once; days are chosen with two presses or typed, and apply with Apply or Enter.',
    props: {
      "aria-label":
        'What the trigger is for when there is no `label`: "Expires". The trigger is named by what it shows (the date, or the placeholder) and reads this as its description.',
      "aria-labelledby": "Names the trigger by the elements with these ids, followed by what it shows.",
      clearable: CLEARABLE,
      defaultValue: "The chosen range on first render.",
      description: "One sentence of help under the control.",
      disabled: "Turns it off: it can't be used, and it looks dimmed.",
      disabledReason: DISABLED_REASON,
      disabledDays: "Returns `true` for days that can't be chosen.",
      fullWidth: FULL_WIDTH,
      id: "The id of the control, so a label elsewhere can point to it.",
      label: "The visible label.",
      layout: "The label above the control (`vertical`) or beside it (`horizontal`).",
      onValueChange: "A preset's range, or the days chosen; `preset` is the preset's id (\"Last 7 days\"), `null` for chosen days. `null` when it is cleared.",
      optional: "Adds “Optional” to the label, for forms where most fields are required.",
      placeholder: 'Shown without a date. Defaults to "Choose a date" ("Choose a date range" for a range) in the provider\'s language.',
      preset:
        'The preset the value is, by its id (or label): the trigger shows its name ("Last 6 months", "All time") and the popover marks it. Set it from where the period lives (the address), with `null` for chosen days. Without it, the trigger names a preset picked here while the range is still that preset\'s.',
      presets: "Defaults to the last 24 hours, 7 and 30 days, this month and last month, named in the provider's language.",
      readOnly: READ_ONLY,
      required: "Marks it as required in a form.",
      size: "The height of the field.",
      value: "The chosen range, when you control it.",
      weekStartsOn: "The first day of the week, from 0 (Sunday) to 6 (Saturday); Monday by default.",
      error: "The error message, shown under the control in the danger color; it marks the control invalid and is read out with its description.",
    },
  },
  TimeInput: {
    description: "Hours and minutes in one field, typed as they are written (0930, 9:30, 9.30) or stepped with the arrows.",
    props: {
      "aria-label": 'Names the group when there is no `label`. Defaults to "Time" in the provider\'s language.',
      defaultValue: "The time on first render, as `HH:mm`.",
      description: "One sentence of help under the control.",
      disabled: "Turns it off: it can't be used, and it looks dimmed.",
      id: "The id of the control, so a label elsewhere can point to it.",
      label: "The visible label.",
      layout: "The label above the control (`vertical`) or beside it (`horizontal`).",
      onValueChange: "Called with the time as `HH:mm` when a whole time changes: after two digits, on blur, or with the arrows.",
      optional: "Adds “Optional” to the label, for forms where most fields are required.",
      readOnly: READ_ONLY,
      required: "Marks it as required in a form.",
      size: "The height of the field.",
      utc: 'Shows "UTC" after the time.',
      value: '"HH:MM" in 24 hours.',
      error: "The error message, shown under the control in the danger color; it marks the control invalid and is read out with its description.",
    },
  },
} satisfies ComponentDocs;
