import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Toolbar: {
    description:
      "The bar over a list, a table or a chart: what narrows it at the start, how it is sorted and shown at the end. What doesn't fit goes to a second line while the end keeps its place on the first. Tab enters it once and Left and Right move between its controls; a field one types in, a Segmented and tabs keep a tab stop of their own.",
    props: {
      action:
        "What adds to the list below, such as a primary `Button`, last in the bar with a tab stop of its own. The controls give way to it first; in a window narrower than 640px a `Button` with a `leadingIcon` keeps its icon alone where that saves a line, its name as its tooltip.",
      "aria-label": 'What the controls are for, such as "Filter requests", for screen readers. Defaults to "Filters" in the provider\'s language.',
      children: "What narrows the list, the search first: `Toolbar.Search`, then `Select`s, or a button that adds a filter.",
      end: "How the list is sorted and shown: a sort `Select`, `DisplayOptions`. It stays together at the end of the first line.",
      filters: "The filters that are set, as `FilterChip`s, on a line of their own under the controls, so these stay where they are however many there are.",
      size: "The room around the bar. By default `inset` in a settings column, and on a phone in every page with a gutter of its own; `md` elsewhere.",
      tabs: 'The list\'s own views at the start of the bar (`Tabs variant="pill"`); the filters then stand at its end, and under the tabs on a narrow screen.',
    },
  },
  "Toolbar.Search": {
    description:
      "The search of the list under a `Toolbar`, a search `Input` in the bar's size: it takes the room the other controls leave and grows no wider than a search needs.",
    props: {
      onClear: "Called when a search's clear circle is pressed or Escape clears it.",
      onValueChange: "Called with the text on every change, also when it is cleared.",
      shortcut: "A shortcut hint at the end of an empty search, hidden while it has focus.",
    },
  },
  "Toolbar.Spacer": {
    description: "Pushes the controls after it to the end of their line. What stays at the end when the bar wraps is the bar's `end`.",
    props: {},
  },
} satisfies ComponentDocs;
