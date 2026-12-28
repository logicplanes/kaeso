import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  CodeBlock: {
    description:
      "Highlighted code on a flat plate without a ring in Kaeso's syntax palette, in every common language, each loaded the first time a block shows it, those of its other tabs once the page is idle: a quiet title bar under a hairline holds the title, the tabs and the copy circle, which otherwise shows on hover beside the first line; line numbers; collapse with a fade at the cut and a toggle hung from the code's edge. Long lines scroll sideways inside 16px of padding at both ends, and the code fades out at an edge with more to scroll to.",
    props: {
      code: "The code to show.",
      collapseAfter: "Collapse beyond this many lines (24 by default; 0 never collapses).",
      copy: "Hide the copy circle.",
      highlightLines: "1-based line numbers to highlight.",
      lang: "The language to highlight (`ts` by default), or `text` to show the code plain. `resolveCodeLang` turns a Markdown fence name such as `py` or `sh` into one.",
      lineNumbers: "Shows line numbers.",
      onCopy: "Called with the code once the copy circle copied it.",
      onTabChange: "Called with the label of the tab a person chooses, to remember it.",
      tab: "The label of the tab to show, such as a language the reader chose before. A label the block lacks leaves its own choice.",
      tabs: "Several versions: \"Python · Node · curl\", shown as pill tabs in the title bar, the chosen one raised on the plate as in a segmented control. Labels stay on one line and the bar scrolls sideways when they don't fit; a tab's `title` names its file beside them. Tabs of similar length share the height of the one with the most lines, so the page below stays where it is; a block that opens on a much shorter tab grows once and keeps that height, and a tab of more than 24 lines takes its own only while it is shown. Lines count before they wrap. A tab's `copies` is what its copy circle copies where the code shown shortens something, such as a long key.",
      title: "A file name in the title bar.",
      wrap: "Long lines wrap instead of scrolling sideways: code in a narrow column (a model's response). They break at spaces, never inside a flag or a name unless it is wider than the line, and then after a separator such as / or _. `phone` wraps them only below 640px, with wrapped parts indented, and scrolls from there up.",
    },
    deprecated: {
      surface: "Leave it out: on the panel it has a plate, inside one it has none. The next minor release removes it.",
    },
  },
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
