import type { ComponentDocs } from "@logicplanes/taso/parts";

export const docs = {
  Waterfall: {
    description:
      "Spans of work on one time axis, such as a session's prompts or its agents: each row names its span, stands under the row that started it, and has a bar from its start to its end, with its value, share and duration at the row's end. A row a person can open is a toggle that narrows what follows. Without room for both, the bar runs under the row's words.",
    props: {
      rows: "The spans in the order they show, each child right after its parent with `depth` one more. A row's bar runs from `start` to `end`; one that took no time is a small mark. `quiet` draws a thin line, for work that came in pieces, `failed` a red bar, where nothing of it worked, and `opens: false` keeps a row plain among rows that open something.",
      "aria-label": 'Names the waterfall for screen readers, such as "The session by agent".',
      scale:
        "How the axis counts: `elapsed` from the first start for spans of seconds or minutes, `clock` with the time of day for a run of hours, and with the dates where a day begins.",
      from: "Where the axis starts, when it should start before the first span, such as at the start of the whole run.",
      to: "Where the axis ends, when it should run past the last span.",
      selected: "The id of the row that narrows what follows; it stands on a fill, its bar keeps its color and the others are grey.",
      onOpen:
        "Makes every row a toggle, but one with `opens: false`: called with the row's id, so the page can narrow its list to that span or widen it again.",
      loading: "Draws skeleton rows of the waterfall's shape while its spans load.",
      loadingRows: "How many skeleton rows a loading waterfall draws; 3 when left out.",
      empty: "The sentence shown when there are no spans.",
    },
  },
} satisfies ComponentDocs;
