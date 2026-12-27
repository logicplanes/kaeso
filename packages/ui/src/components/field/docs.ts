import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Field: {
    description:
      "The label over a control, with a sentence of help and what is wrong under it, all of it read out with the control. Every field takes `label`, `description` and `error` itself; `Field` is for what has none of them: a group of choices, or a control with a button beside it. When a form in a dialog or a `form` is refused, the first field with a new `error` takes the focus.",
    props: {
      children: "The control. A group of choices, or a control with a button beside it, works too.",
      description: "One sentence of help under the control.",
      disabled: "Turns off every field inside that doesn't say `disabled` itself.",
      error:
        "What is wrong and how to put it right, in one sentence under the control: it marks the field and is read out with it. The first field of a refused form takes the focus by itself.",
      id: "The id of the control inside, so the label points to it.",
      invalid: "Marks the field invalid without a message.",
      label: "The field's label.",
      layout: "Where the label stands: over the control, or beside it where the field has the room.",
      optional: "Says at the end of the label's line that it may stay empty. A field that has to be filled in says nothing.",
      required: "Tells a screen reader that it has to be filled in.",
    },
  },
  Fieldset: {
    description: "Fields that belong together under one heading, which a screen reader says with each of them.",
    props: {
      description: "One sentence of help under the heading; it also describes the group.",
      legend: "The heading of the group of fields, read out as the group's name.",
    },
  },
} satisfies ComponentDocs;
