import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Code: {
    description:
      "A name, a value or a command inside a sentence, written exactly as it is typed, as large as the words around it. A name stays whole and moves to the next line with its punctuation; a command breaks between its words, and a very long name at its separators. A value that stands alone, such as a tool's name in a list, is `Text mono`; one to copy a `CodeBlock` or a `CopyButton`.",
    props: {
      flow: "`cell` in a narrow table column, where only a short name stays whole. `box` is deprecated and drawn as `text`: the next minor release removes it.",
      whole:
        "Keeps it on one line however long it is, where a name must not come apart, such as in the first column of a table. Without it the length decides.",
    },
    deprecated: {
      shape: "Deprecated: goes with the next minor release. Code in a sentence has one shape.",
    },
  },
  CodeText: {
    description:
      "A message whose names stand between backticks, as Kaeso's errors and hints write them, with each of them as `Code`. A backtick without a partner stays as it is.",
    props: {
      text: 'The message: "Send `model` with every request."',
    },
  },
} satisfies ComponentDocs;
