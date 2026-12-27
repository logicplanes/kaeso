import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  Dashboard: {
    description:
      "An overview page's numbers, charts and lists on one raised surface split by hairlines, its numbers set medium, tight and tabular. Its columns follow its own width, not the window's, so beside an open sidebar or in a narrow window it keeps one column until each of its columns has room for a cell's title and note; each `DashboardCell` takes its span through `className`, with the variant of the columns it spans in (`@dashboard-3:col-span-2` in three). Put `MetricTabs` first, so the totals lead and pick what the chart beneath them shows.",
    props: {
      "aria-label": 'The surface\'s accessible name, such as "Usage in the period".',
      busy: "Keeps the numbers on screen, a step back, while the next ones load.",
      headingLevel: "The level of the cells' titles: 3 below a section's heading (the default), 2 when the page's title is the only heading above.",
      children: "`MetricTabs` and `DashboardCell`s.",
      wideColumns:
        "More columns once the dashboard is wide enough for those too, when its cells need more room each than `columns` alone would leave them: two from 768px and four from 1024px keeps every cell wide enough to read. A cell spans in both (`@dashboard-2:col-span-1 @dashboard-4:col-span-2`).",
      surface:
        "How the cells meet: `grid` joins them on one surface split by hairlines, for totals with the chart they pick; `cards` sets each apart, for lists and charts that stand alone, and on a phone leaves the surfaces out, so they run from margin to margin.",
      columns:
        "Columns once the dashboard is wide enough for them: two from 768px of its own width, three and twelve from 960px, four from 1024px, five from 1280px, six from 1536px. 12 for free layouts.",
    },
  },
  DashboardCell: {
    description:
      "One cell of a `Dashboard`: its title, at most one or two quiet buttons beside it, and its content. Text and numbers sit on the cell's text edge through `Readout` and `CellInset`; `RankList` rows run from the cell's own edge so their hover fills line up with the label.",
    props: {
      actions:
        'Quiet, on the title\'s line, ending on the edge of the rows: "All 7" where the cell shows a part of a list, the page\'s name where that page is called something else ("Audit log"), or an icon that changes how the cell shows it. The count stands there, not in the title, so the title holds still while it loads.',
      children: "The cell's content: a `Readout`, then a chart, a meter or a `RankList`.",
      href: "Turns the title into a link with a chevron, to the page that tells the cell's whole story.",
      lead: "What stands above the title, across the cell: `MetricTabs` with `figures` over the chart they pick. Alone in its cell it ends the cell, for figures over a table.",
      title: 'What the cell shows: "Cache hit", "Models by requests".',
    },
  },
  CellHeader: {
    description:
      "The line over what a cell holds, as every `DashboardCell` draws it for its `title`. Place one yourself where a chart under a cell's figure needs a name and actions of its own.",
    props: {
      actions: "Buttons at the line's end, such as View as table.",
      href: "Turns the title into a link with a chevron.",
      sub: "A second line in a cell, under its figure: a heading one level below the cell's own.",
      title: 'What follows shows: "Per day, UTC".',
    },
  },
  CellInset: {
    description:
      "Places a chart, a meter or a note on the cell's text edge, 12px in from where rows start, so it lines up with the label and the number above.",
    props: {
      children: "What sits on the text edge.",
      grow: "Takes the cell's remaining height, so a chart or a note can sit at the bottom with `mt-auto`.",
    },
  },
  MetricTabs: {
    description:
      "The head of a `Dashboard`'s lead chart. With `figures`, as every page of Kaeso has it, each total stands under its name with its change, and the chosen one at full strength over a line in ink. Without it a row of pills names the metrics and only the chosen one's total stands under them. It decides what the chart below draws; arrow keys, Home and End move between them.",
    props: {
      "aria-label": 'The tabs\' accessible name, such as "Metric to chart".',
      controls: "The id of the chart the tabs drive.",
      figures:
        "Every total under its name with its change, in one row of equal columns, two by two on a phone, over a rule from edge to edge. The chosen one's line slides along the row to the next. Put it in a `DashboardCell`'s `lead`.",
      items:
        'One tab per total: `id`, `label`, the formatted `value`, an optional `change` and a `detail` such as "vs. prior 30 days"; with `figures`, `about` says in a tooltip and to screen readers what the change compares, or why there is none, and `trendColor` is the colour of its `trend`.',
      loading: "While the totals load: the pills stay usable, and the headline keeps its height and shows the number's shape.",
      orientation:
        "Deprecated: the next minor release removes it. Pills over one headline (`horizontal`), or totals in a side column (`vertical`) from 1280px and a two-by-two grid below it, each tab with its number on its own line and its trend underneath.",
      onValueChange: "Called with the chosen tab's id.",
      value: "The chosen tab's id.",
    },
  },
  Readout: {
    description:
      "A cell's number on its text edge: the value and an optional unit word, then a line with its change or a quiet note. The line is always there, empty or loading too, so readouts side by side start their content at the same height and a note that arrives with the data moves nothing.",
    props: {
      change: "The change against the previous period, written as text by `Delta`.",
      detail: 'A quiet note after the change: "0.7% of requests".',
      label: "A small label above a `sm` readout, when two sit side by side.",
      loading: "While the number loads: the readout keeps its height.",
      size: "The main number of a cell (`md`), or a smaller one beside another (`sm`).",
      unit: 'The word after the number, on its baseline: "tokens".',
      value: 'The number, already formatted: "$60.45", "48%".',
    },
  },
  RankList: {
    description:
      "The top rows of a breakdown, largest first: the name, its share and its number, with a bar behind the name that ends before the figures, so the largest row never reads as a chosen one. A row with an `href` is a link to what it counts, such as the request logs filtered to that model. Without `share` the rows are plain: the latest of something.",
    props: {
      "aria-label": "The list's accessible name.",
      empty: 'What an empty list says, in one quiet line where its first row would be: "Nothing in this period".',
      error:
        "Set when the rows couldn't load. With no rows yet it takes the place of the list, so a failure never reads as nothing in this period; rows already shown stay after a failed refresh. A string becomes its title.",
      items:
        'The rows: `id`, `label` (plain text cuts itself and shows whole on hover), `value`, `secondary` (the share or a time), `change` against the previous period (a fraction with its `better` side, or a word such as "New"; in a narrow list it takes the place of `secondary`, so the name keeps its room), `share` for the bar, and `href` for the page a row leads to.',
      loading: "While the rows load: `rows` lines of their shape.",
      onOpen:
        "Called with a row's id when it is chosen, for a row that changes something in place, such as a filter; one that leads to a page takes an `href`. Without either, or with `opens: false`, a row is plain text.",
      fill: "Shares the cell's height among the rows, up to 56px each, so a short list ends with the cells beside it.",
      onRetry: "Loads the rows again; shows Try again under a failure.",
      rows: "How many lines the list holds room for: the loading state shows that many, and while it can load (`loading` is passed) a short or empty list keeps that room, so nothing under it moves; in a `Dashboard` of one column it doesn't.",
    },
  },
  ModelCard: {
    description:
      "A model worth a look, as a cell of a `Dashboard`: its provider's tile, name and id, a line about it, a few facts such as context and price, and one action.",
    props: {
      action: 'One button: "Add to this project", "Open in models".',
      badge: 'A status beside the tile, such as "New".',
      detail: "One line about the model, such as when it was released.",
      facts: "Two to four label and value pairs: context, price per million tokens.",
      model: "The model's id, in mono.",
      name: "The model's name.",
      mark: "The provider's tile: a `ProviderBadge` at size `lg`.",
    },
  },
  AboutHeader: {
    description:
      "The head of an About page, centred and monochrome: the wordmark set large, a tagline, then the running version as a figure under its quiet label, its badge and date, and the actions.",
    props: {
      actions: "One or two buttons, such as What's new; none of them `primary`.",
      badge: 'A badge after the version, such as "Pre-release".',
      meta: "One short line beside the badge, such as when the release was published.",
      name: 'The wordmark\'s accessible name: "Kaeso" unless the app has another.',
      tagline: "What the app is, in one line under the wordmark.",
      version:
        "The running version alone, set as a figure. Leave it out until it is known: the name draws alone, and the version, badge, date and actions come in together under it.",
      versionLabel: 'The quiet label over the version: "Version".',
    },
  },
  Announcement: {
    description:
      "One piece of news across the top of a home page: a title set large and tight, what kind of news it is under it (never above it: no eyebrows), a line and an action on a flat surface, and with `accent` Kaeso's squares in the news's own colour beside them, in the page's mode. It can be closed.",
    props: {
      accent:
        "The news's hue in OKLCH degrees, such as a release's from `releaseArtHue`: draws Kaeso's squares and their light to the right of the words, tinted on a light card and lit on a dark one, once the announcement is 512px wide.",
      actions: "One or two buttons; the main one `primary`.",
      description: "A sentence in lines of about 70 characters, two at most; it keeps the room of two, so the announcement is as tall while it loads as after.",
      eyebrow: 'What kind of news: "New release". It stands under the title as a small label, never above it.',
      onDismiss:
        "Shows a close button in the top right corner and is called when it is pressed; the app remembers which news was closed and leaves the announcement out.",
      quiet:
        "News that shouldn't lead the page, such as a pre-release: one slim row with the title, its kind (under the title when narrow) and the action, without a description or the accent.",
      title: "The news itself.",
    },
  },
  Legend: {
    description:
      "A chart's key: a solid line for this period, a dashed one for the period it is compared with. It says each series' total too, unless the totals already stand beside the chart.",
    props: {
      items:
        "One entry per series: `label`, `color`, `dashed` for the comparison, and `value` for its total; leave `value` out when a tab above already says it.",
    },
  },
} satisfies ComponentDocs;
