import type { ComponentDocs } from "@logicplanes/taso/parts";

export const docs = {
  DiffView: {
    description:
      "Two versions of a text side by side in one column: removed lines on red, added lines on green, the changed words inside them marked, syntax highlighted, and long unchanged runs folded away.",
    props: {
      after: "The new version.",
      before: "The old version.",
      context: "Unchanged lines kept around each change before the rest folds (3 by default).",
      copy: "Hide the copy circle, which copies the diff with + and - markers.",
      lang: "The language of both versions to highlight (`text` by default). `resolveCodeLang` turns a fence name such as `py` or `sh` into one.",
      lineNumbers: "Shows the old and the new line numbers.",
      title: "A name in the title bar, beside the count of added and removed lines.",
      wrap: "Long lines wrap instead of scrolling sideways, keeping their indent: values in a narrow column such as a sheet.",
    },
    deprecated: {
      surface: "Leave it out: on the panel it has a plate, inside one it has none. The next minor release removes it.",
    },
  },
  JsonView: {
    description:
      "A folding JSON tree for request and response bodies, drawn like facts: names in grey, what they say in ink. What is folded says what it begins with, a text of more than 24 lines or 2,000 characters starts folded, and a line break inside a text is written and made. A row copies its value or its path, the first one the whole JSON. It is one tab stop: the arrow keys move between rows and open and close them, ⌘C or Ctrl C copies the row's value, with Alt its path.",
    props: {
      defaultDepth: "Levels open at first (2 by default).",
      query: "Marks this text in keys and values, and opens what has it.",
      value: "The data to show as formatted JSON.",
    },
    deprecated: {
      surface: "Leave it out: on the panel it has a plate, inside one it has none. The next minor release removes it.",
    },
  },
} satisfies ComponentDocs;
