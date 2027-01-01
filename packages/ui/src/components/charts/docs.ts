import type { ComponentDocs } from "@logicplanes/taso/parts";

export const docs = {
  ShareBar: {
    description:
      "One bar split into the parts of a whole, with each part's name, value and share under it: in columns where all of them fit on one line, else in rows with the figures at the end. Pointing at a part, or the arrow keys, brings it out in the bar and the legend, with its exact value and its share where the legend has no room for them.",
    props: {
      "aria-label":
        'What is divided ("Cost by project"), the start of the bar\'s accessible name, which goes on with every part. With `tokens` it is "Tokens" by itself.',
      entries: "How many parts the legend holds room for, loading or not, so nothing under it moves when they arrive.",
      formatShort:
        "Writes the legend's values shorter, such as 60.4M, while pointing at a part still shows what `formatValue` writes. With `tokens` it does so by itself.",
      formatValue: "Writes each part's value. Defaults to `formatNumber`.",
      legend: "Shows the parts with their figures under the bar (on by default).",
      loading: "While the parts load: the bar and its legend in their shape, so nothing under them moves when they arrive.",
      names: "Every name the legend may show, while loading too, so that it stands in columns or in rows from the start. It counts with `entries`.",
      slices: "The parts of the whole, each with an `id`, a `label`, a `value` and an optional `color`. A part of 0 stands in the legend alone.",
      tokens:
        "In place of `slices`, the kinds of tokens by count: input, output, cache reads and writes, reasoning, each always in its own color. A kind left out isn't listed, for kinds that can't apply, such as output for embeddings; pass 0 to list it.",
    },
  },
} satisfies ComponentDocs;
