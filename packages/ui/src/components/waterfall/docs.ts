import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Waterfall: {
    description:
      "Spans of work on one time axis, such as a session's prompts or its agents: each row names its span, nests under the row that started it with a 1px guide, and draws a bar from its start to its end, then its duration, share and value in columns of their own. A row a person can open is a toggle that narrows what follows; on a phone the bar runs under the row's words.",
    props: {
      rows: "The spans in the order they show, each child right after its parent with `depth` one more. A row's bar runs from `start` to `end`; one that took no time draws as a 2px mark, and a `quiet` one draws faint, for work that came in pieces.",
      "aria-label": 'Names the waterfall for screen readers, such as "The session by agent".',
      scale: "How the axis counts: `elapsed` from the first start for spans of seconds or minutes, `clock` with the time of day for a run of hours.",
      from: "Where the axis starts, when it should start before the first span, such as at the start of the whole run.",
      to: "Where the axis ends, when it should run past the last span.",
      selected: "The id of the row that narrows what follows; it draws filled and the other bars step back.",
      onOpen: "Makes every row a toggle: called with the row's id, so the page can narrow its list to that span or widen it again.",
      loading: "Draws skeleton rows of the waterfall's shape while its spans load.",
      loadingRows: "How many skeleton rows a loading waterfall draws; 3 when left out.",
      empty: "The sentence shown when there are no spans.",
    },
  },
} satisfies ComponentDocs;
