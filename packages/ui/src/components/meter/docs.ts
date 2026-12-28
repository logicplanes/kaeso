import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Meter: {
    description:
      'How much of a budget, a limit or a quota is used: label and value, a 6px bar cut square like a plate, a caption. The bar turns amber from 80% and red at the limit, or stays amber where the limit only alerts; the value steps up to the text color with it, and screen readers hear "near the limit" or "limit reached" after it. Each alert still to come is a gap in the track; pointing at the bar names them all. Anything used at all shows. In light and dark the bar\'s end keeps 3:1 against the track.',
    props: {
      "aria-label": "The accessible name, for when there is no visible label.",
      caption: '"Resets in 12 days"; once the limit is reached, say what happens, such as "Requests are refused until 1 January".',
      hard: "Whether something is refused at the limit (`true`, the default) or it only alerts (`false`): then the bar stays amber.",
      label: "The label above the bar. Plain text is cut with an ellipsis and shows whole on hover; anything else cuts itself.",
      leading: "Leading content in the label row (an icon).",
      thresholds: "Alerts as ratios, such as [0.5, 0.8]: gaps in the track ahead of the bar. They don't change its color.",
      tone: "Colors the bar by how full it is (`auto`) or keeps it neutral, for a share that can't run out.",
      trailing: "Content after the label, such as a badge.",
      value: "0–1, or more when over the limit; `NaN` when it isn't known.",
      valueLabel: '"$32.10 of $50.00"',
      valueText:
        'What screen readers hear as the value when `valueLabel` is not plain text, such as a shortened figure with the exact one in a tooltip: "10,624,184 of 100,000,000".',
    },
    deprecated: {
      shape: "The next minor release removes it with the `gauge`, a half circle with the number in its middle; the bar says the same in less room.",
    },
  },
  Progress: {
    description:
      "How far a piece of work is, for anything over a second: a 6px bar that fills, or one a piece runs along while the amount isn't known. With reduced motion that piece spans the width and pulses instead, so it never reads as a third done.",
    props: {
      "aria-label": "The accessible name, for when there is no visible label.",
      label: "What is being done, above the bar.",
      value: "0–1; omit while it isn't known.",
      valueLabel: '"3 of 4"',
    },
  },
} satisfies ComponentDocs;
