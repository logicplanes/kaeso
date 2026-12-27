import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Input: {
    description:
      'One line to type into: a name, an address, a key, a search. Takes its label, description and error itself. `type="search"` makes it a search with a clear circle, `type="password"` a password with a reveal circle, and `secret` a masked key.',
    props: {
      align: "Text alignment of the value; numbers align to the end with tabular digits.",
      defaultRevealed: "Starts a password or secret shown instead of masked.",
      description: "One sentence of help under the control.",
      invalid: "Shows it as invalid; pair it with a message that says what to fix.",
      label: "The visible label.",
      layout: "The label above the control (`vertical`) or beside it (`horizontal`).",
      leadingIcon: "An icon before the text.",
      onClear: "Called when a search's clear circle is pressed or Escape clears it.",
      optional: "Adds “Optional” to the label, for forms where most fields are required.",
      prefix: 'Text before the value: "https://".',
      secret: "Masks a key or token behind a reveal circle, sets it in mono when revealed, and keeps it out of autocomplete and password managers.",
      shortcut: "A shortcut hint at the end of an empty search, hidden while it has focus.",
      size: "The height of the input: `sm` in a toolbar or a row, `md` in a form, `xl` on a sign-in page. `lg` stays for older code only.",
      suffix: 'Text after the value: "USD", "/ min".',
      trailing: "Any trailing element (a button, a Kbd).",
      error: "The error message, shown under the control in the danger color; it marks the control invalid and is read out with its description.",
    },
  },
  NumberInput: {
    description:
      "A number to set: days to keep, seconds to wait, an amount to spend. Takes a comma or a point as the decimal sign and an amount as it was copied, and gives it as an exact decimal string.",
    props: {
      align: "Where the number stands: beside its `prefix` (`start`), or without one at the end, before its unit (`end`).",
      defaultValue: "The number on first render, as text.",
      description: "One sentence of help under the control.",
      hideStepper: "No minus and plus, for what one types rather than nudges: an amount of money, a price, a count of tokens. The arrow keys still step.",
      loneMark:
        "What one point or comma alone before three digits is, where the language would guess wrong: `decimal` in a price, a factor or a share, so 1.125 pasted from another language's page stays 1.125, `thousands` in a count of tokens. Without it the language decides.",
      integer: "Whole numbers only, such as a count of days: a numeric keypad on phones, and thousands separators only from five digits on.",
      invalid: "Shows it as invalid; pair it with a message that says what to fix.",
      label: "The visible label.",
      layout: "The label above the control (`vertical`) or beside it (`horizontal`).",
      leadingIcon: "An icon before the text.",
      max: "The highest number allowed.",
      min: "The lowest number allowed.",
      onValueChange: "Called with the number as text, as typed.",
      optional: "Adds “Optional” to the label, for forms where most fields are required.",
      prefix: 'Text before the number, such as a currency sign: "$".',
      size: "The height of the input.",
      step: "What one press or arrow key adds, as a decimal string; Shift, Page Up and Page Down take ten.",
      suffix: 'Text after the value: "USD", "/ min".',
      trailing: "Any trailing element (a button, a Kbd).",
      unit: 'Unit after the value: "USD", "tokens", "/ min".',
      value: 'The exact value as a decimal string ("12.50"). Never a float.',
      error: "The error message, shown under the control in the danger color; it marks the control invalid and is read out with its description.",
    },
  },
  OTPInput: {
    description:
      "Six rounded-14 cells for TOTP codes, over one accessible input: the cells share the row's width up to the 400px sign-in column, so they line up with the fields and buttons around them; paste fills every cell, Backspace moves back, the browser can offer the code.",
    props: {
      defaultValue: "The code on first render.",
      invalid: "Shows it as invalid; pair it with a message that says what to fix.",
      length: "How many characters the code has.",
      onComplete: "Called once every cell is filled.",
      onValueChange: "Called with the code as it is typed.",
      value: "The code typed so far, when you control it.",
    },
    deprecated: {
      size: "Leave it out: the cells are as tall as an `xl` input. The next minor release removes it.",
    },
  },
  TagInput: {
    description:
      "Several values one types or pastes, each a tag: Enter, a separator or leaving the field makes one, a press on it turns it back into text, its cross takes it out.",
    props: {
      "aria-label": "The accessible name, for when there is no visible label.",
      defaultValue: "The tags on first render.",
      description: "One sentence of help under the control.",
      disabled: "Turns it off: it can't be used, and it looks dimmed.",
      disabledReason: "Why it is off, said under the label, or as its tooltip where it has none; it can then still be reached with Tab.",
      id: "The id of the control, so a label elsewhere can point to it.",
      inputMode: "Which keyboard a phone shows, such as `email` or `url`.",
      label: "The visible label.",
      layout: "The label above the control (`vertical`) or beside it (`horizontal`).",
      name: "The field name the value is sent under in a form.",
      onInputValueChange: "Called with the text typed but not added as a tag yet, so a form can count it before it is added.",
      onValueChange: "Called with the tags whenever one is added or removed.",
      optional: "Adds “Optional” to the label, for forms where most fields are required.",
      placeholder: "Text shown while there is no value.",
      required: "Marks it as required in a form.",
      readOnly: "Shows the tags without letting anyone change them; it can still be reached with Tab.",
      separators:
        "Characters that end a tag, besides Enter: comma, space and semicolon unless you say otherwise, each also as Chinese and Japanese keyboards write it. Pasted text also splits at line breaks and tabs, and of `Name <address>` only the address is taken.",
      size: "`sm` (32) beside small fields, `md` (36, the default) in forms, `xl` (48) in sign-in and setup forms; it grows as tags wrap.",
      validate:
        "Return true for a valid tag, or a message saying what is wrong. Invalid tags stay, marked with a danger ring, and show the message as their tooltip; that of the first one, or of the one chosen by keyboard, also shows under the field.",
      value: "The tags, when you control them.",
      error: "The error message, shown under the control in the danger color; it marks the control invalid and is read out with its description.",
    },
  },
  Textarea: {
    description:
      "A field for several lines: it grows with what is written, then scrolls, and with `maxLength` it says how full it is before nothing more fits.",
    props: {
      description: "One sentence of help under the control.",
      invalid: "Shows it as invalid; pair it with a message that says what to fix.",
      label: "The visible label.",
      layout: "The label above the control (`vertical`) or beside it (`horizontal`).",
      maxRows: "Lines before it scrolls.",
      mono: "For code, JSON and ids: the monospace font, and no spelling marks, corrections or capitals from the browser.",
      optional: "Adds “Optional” to the label, for forms where most fields are required.",
      resize: "Grows with its content (`auto`) or can be resized by hand (`vertical`).",
      size: "The size of the one-line fields it stands beside: `sm` in panels and compact forms.",
      error: "The error message, shown under the control in the danger color; it marks the control invalid and is read out with its description.",
    },
  },
} satisfies ComponentDocs;
