import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Delta: {
    description:
      'A change written as text, "↑16%", in the success or danger text color only when one direction is better, and said as "better" or "worse" to screen readers. No pill: it sits beside a quiet note such as "vs. prior 30 days".',
    props: {
      better:
        "Which direction is good: `up` by default, `down` for errors and latency, `none` for a number such as requests or cost where more is neither good nor bad. A change of `none` is written in the secondary text color and says nothing to screen readers about better or worse.",
      unit: '`percent` (the default), or `points` for a share such as an error rate: a value of -0.0003 then reads "↓0.03 pt", since a percentage of a percentage is misread.',
      value: "The change as a fraction: 0.16 for 16% more, -0.04 for 4% less.",
    },
  },
  RollingNumber: {
    description:
      "A formatted number whose digits roll to their new value when it changes, each digit a column sliding to its place, and characters that join it (the fifth digit of 10,000) drop in. It sits still on first paint, and with reduced motion the digits change in place. The page's text stays the value itself, for screen readers, tests and copying.",
    props: {
      value: 'The number, already formatted: "59,415", "$62.19", "137.1M".',
    },
  },
} satisfies ComponentDocs;
