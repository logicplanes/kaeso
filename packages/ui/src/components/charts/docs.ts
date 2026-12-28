import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  BarChart: {
    description:
      "Bars for comparing values across categories: side by side, stacked, or across for names too long to stand under a bar. The category under the pointer, or reached with the arrow keys, shows its tooltip; the legend pills show and hide series.",
    props: {
      "aria-label": 'The chart\'s accessible name ("Requests by model").',
      axis: "Where the values stand: `beside` the plot on its right, or `inside` it, where the bars leave room only for the values of the highest and the lowest line. By default `inside` on a phone and `beside` elsewhere; horizontal bars always name their values beside them.",
      axisLabels:
        'Shorter names under the bars, one per category ("3 Aug" for "Week of 3 Aug"); the tooltip, the table and screen readers keep the categories. Name the year where one begins ("Aug", "Dec", "2026", "Feb"), and pass `dates`: where the labels don\'t all fit, the axis keeps every nth, and keeps that one before the newest (`axisLabelIndexes`).',
      categories: "The names along the category axis, one per bar group, in order. They also head the tooltip and the data table.",
      dates:
        'The day each category begins, one per category: a `Date`, or an ISO day ("2026-01-05"). Where the axis thins its labels, it keeps the ones where a year begins (the month after December, the first week in January), read from these, so every language keeps the same labels.',
      empty:
        "Shows the empty state (`emptyText`) in place of the data, over the baseline and the category axis. By default it shows when there is no value at all; zeros are data.",
      emptyText: 'What the empty state says. Defaults to "No data for this period" in the provider\'s language.',
      emphasized: "The one category the chart is about, such as the day a page shows: its bar keeps its color, the others stand in grey around it.",
      error:
        "The data failed to load: the chart keeps its height, hides its legend and table toggle, and says so quietly, with Try again when there is `onRetry` and otherwise a hint to reload the page. A string names what failed and becomes the title; the gateway's message stays in the toast where the request fails.",
      formatValue:
        "Formats values in the tooltip, the table and beside horizontal bars. Without it, values are written in full and the axis in short form (1.2M). The axis ends on a line at or over the highest value; a horizontal bar whose name doesn't fit has the full name in its tooltip.",
      height: "The plot's height in px (240 by default).",
      hideLegend: "Leaves the legend out, for a page that names the series in its own words.",
      highlight: "Highlight a category as the pointer does, with its tooltip: a linked view, or the states pages.",
      layout: "`grouped` puts each category's bars side by side (default), `stacked` stacks them, and `horizontal` draws bars across for rankings.",
      loading:
        "The data is loading: the chart keeps its height and is marked busy; data already on screen dims and breathes, and with none yet the plot is a skeleton.",
      onRetry: "Called when Try again is pressed after `error`; without it, the button doesn't show.",
      partial:
        'Marks the `first` or `last` category as covering only part of its span: it is drawn faint in a dashed outline, which the legend names, and its tooltip says "partial". `ongoing` marks the last one as still counting, such as today, and says "so far".',
      series:
        "The bars' series, each with an `id`, a `label`, one value per category and an optional `color`. Colors otherwise come from the series order by `id`; one series takes series 1. Negative values grow down from the zero line. With two or more, the legend shows and hides them.",
      shares:
        "Shows each series' share of the category's total in the tooltip, and a stack's total in its heading (on by default). Turn it off when the series don't add up to one thing, such as errors within requests.",
      view: "Shows the chart or its table as the page says, in place of the chart's own View as table, for a page whose header holds that button.",
    },
  },
  Donut: {
    description:
      "A ring of shares with the total in the center and a legend beside it, or under it when narrow, its rows divided by hairlines. Use it for a few parts of one whole.",
    props: {
      "aria-label": 'The chart\'s accessible name ("Requests by model").',
      empty:
        "Shows the empty state (`emptyText`) in place of the ring and legend. By default it shows when every value is 0, since a ring of nothing has no shares.",
      emptyText: 'What the empty state says. Defaults to "No data for this period" in the provider\'s language.',
      error:
        "The data failed to load: the chart keeps its height, hides its legend and table toggle, and says so quietly, with Try again when there is `onRetry` and otherwise a hint to reload the page. A string names what failed and becomes the title; the gateway's message stays in the toast where the request fails.",
      formatValue: "Formats the total in the center and the values in the legend. Defaults to `formatNumber`.",
      loading:
        "The data is loading: the chart keeps its height and is marked busy; data already on screen dims and breathes, and with none yet the plot is a skeleton.",
      onRetry: "Called when Try again is pressed after `error`; without it, the button doesn't show.",
      size: "The ring's diameter: `sm` 140px, `md` 160px (default) or `lg` 180px.",
      slices:
        "The parts of the whole, each with an `id`, a `label`, a `value` and an optional `color`. Slices under 2% are grouped as Other when there are two or more, and past the eighth slice the rest are grouped too, so no two slices share a color.",
      total:
        "Replaces the total in the center, which is otherwise the sum of the slices written with `formatValue`. A long total steps down a size to fit the ring.",
      totalLabel: 'The word under the total. Defaults to "Total" in the provider\'s language.',
    },
  },
  Heatmap: {
    description:
      "A grid of cells shaded on a five-step ramp, for one value across two dimensions such as hour by weekday. One tab stop: the arrow keys move between cells and show each value, the table toggle lists them all, and a grid wider than its column scrolls with a fade at the edge.",
    props: {
      "aria-label": 'The chart\'s accessible name ("Requests by model").',
      columnLabelEvery: "Labels every nth column, starting with the first (3 by default), so dense columns stay readable.",
      columns: "The column labels, left to right (hours, or weeks).",
      formatValue: "Formats a cell's value for its tooltip, the table and screen readers. Defaults to `formatNumber`.",
      rows: "The row labels, top to bottom (weekdays). With no rows or columns the chart shows its empty state.",
      values: "The values by row, then column: `values[row][column]`. The darkest step is the largest value.",
    },
  },
  Sankey: {
    description:
      "A flow diagram, such as requests from keys to models to providers, with ribbons as wide as each flow. Hovering a node, or reaching it with the arrow keys, highlights its paths. Each column keeps room for its labels; when narrow, the values go first, then long names end in an ellipsis.",
    props: {
      "aria-label": 'The chart\'s accessible name ("Requests by model").',
      empty: "Shows the empty state (`emptyText`) in place of the data. By default it shows when no link carries a value.",
      emptyText: 'What the empty state says. Defaults to "No data for this period" in the provider\'s language.',
      error:
        "The data failed to load: the chart keeps its height, hides its legend and table toggle, and says so quietly, with Try again when there is `onRetry` and otherwise a hint to reload the page. A string names what failed and becomes the title; the gateway's message stays in the toast where the request fails.",
      formatValue: "Formats the values beside the nodes and in the data table. Defaults to `formatNumber`.",
      height: "The diagram's height in px (320 by default).",
      links: "The flows, each with a `source` and a `target` node `id` and a `value`.",
      loading:
        "The data is loading: the chart keeps its height and is marked busy; data already on screen dims and breathes, and with none yet the plot is a skeleton.",
      nodes: "The nodes, each with an `id` and a `label`. Columns follow from the links.",
      onRetry: "Called when Try again is pressed after `error`; without it, the button doesn't show.",
    },
  },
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
  Sparkline: {
    description: "A small line of one series beside a value, its newest point marked. In a row it is a line alone; higher ones have a fill under it.",
    props: {
      formatValue: 'Writes a value in the tooltip, such as "1,467" or "$2.06".',
      fromZero:
        "Starts the scale at zero instead of the lowest value, for amounts, counts and rates: 47% to 49% is a calm line then, and a day of half the requests stands half as high.",
      height: "The height of a fluid sparkline in px; 32 by default.",
      labels: "One name per value, such as each day; with them the sparkline can be inspected by pointer or arrow keys, with a crosshair and a tooltip.",
      partial:
        'Marks the newest value as not whole: the line to it is dashed. `ongoing` is for one that still counts, such as today, and its tooltip says "so far"; `last` is for one whose time was cut short, and says "partial".',
      seriesLabel: "What the values are, named in the tooltip. Leave it out where the words beside the line say it: the tooltip is one line then.",
      "aria-label": 'The chart\'s accessible name ("Requests by model").',
      color: "The line's color (`var(--k-viz-1)` by default). Pass `seriesColor(id)` to match the series elsewhere.",
      fluid: "Fills the container's width at 32px high, or at `height`. Otherwise it is 80×24.",
      values: "The values in order, oldest first. One value is a dot at the newest end; none, or nothing but zeros, is a quiet flat line.",
    },
  },
  Swatch: {
    description:
      "The small mark of a series' colour, as legends and tooltips draw it, for a figure in words that stands for one series of the chart beside it.",
    props: {
      color: "The series' colour, such as `seriesColor(0)` or `var(--k-danger)`.",
      dotted: "A row of dots in place of the line, for a comparison.",
      off: "Drawn hollow, for a series that is hidden.",
      shape: "`square` for areas and bars (default), or `line` for lines.",
    },
  },
  TimeseriesChart: {
    description:
      "A line or area chart of values over time, such as usage, with a crosshair and tooltip. The point under the pointer, or reached with the arrow keys, shows its values.",
    props: {
      formatAxis: "Writes the values along the axis, such as 2.5M where `formatValue` writes 2,500,000 in the tooltip and the table.",
      axis: "Where the values stand: `beside` the plot on its right, or `inside` it on their lines, so the plot takes the whole width and names three or four dates. By default `inside` on a phone and `beside` elsewhere.",
      view: "Shows the chart or its table as the page says, in place of the chart's own View as table, for a page whose header holds that button.",
      "aria-label": 'The chart\'s accessible name ("Requests by model").',
      empty:
        "Shows the empty state (`emptyText`) in place of the data, over the baseline and the time axis. By default it shows when there are no points; zeros are data and draw a flat line on the baseline.",
      emptyText: 'What the empty state says. Defaults to "No data for this period" in the provider\'s language.',
      error:
        "The data failed to load: the chart keeps its height, hides its legend and table toggle, and says so quietly, with Try again when there is `onRetry` and otherwise a hint to reload the page. A string names what failed and becomes the title; the gateway's message stays in the toast where the request fails.",
      formatTick: 'Names the times under the axis ("3 Aug", "2026"). Defaults to calendar ticks in `timeZone`; pass it with `tickAt="points"` for buckets.',
      formatTime:
        'Names a point\'s time in the tooltip, the table and for screen readers, where a point stands for more than its instant: "Week of 3 Aug", "Aug 2026".',
      formatValue:
        "Formats values in the tooltip, the table and on the axis. Without it, values are written in full and the axis in short form (1.2M), and the axis takes the room its widest label needs. The axis ends on a line over the highest value.",
      height: "The plot's height in px (240 by default).",
      hideLegend: "Leaves the legend out, for a page that names the series in its own words; a single series never has one.",
      highlight: "Highlight a point in time as the pointer does, with the crosshair and tooltip: a linked view, or the states pages.",
      kind: "`line` draws lines (default), `area` adds a light fill under each line, and `stacked` stacks the areas.",
      loading:
        "The data is loading: the chart keeps its height and is marked busy; data already on screen dims and breathes, and with none yet the plot is a skeleton.",
      onRetry: "Called when Try again is pressed after `error`; without it, the button doesn't show.",
      partial:
        'Marks the `first` or `last` point as covering only part of its span: the line to it is dashed and its tooltip says "partial". `ongoing` marks the last one as still counting, such as today, and says "so far".',
      series:
        "The series, each with an `id`, a `label`, `points` of `t` (a time) and `v`, and an optional `color`. `dashed` draws one as a row of dots without an area, for a comparison such as the days before.",
      shares:
        "Shows each series' share of the point's total in the tooltip (on by default). Turn it off when one series is part of another, such as errors within requests.",
      threshold: "A line at a limit, such as a daily budget, with its name written on it; the axis always reaches it.",
      tickAt:
        "`time` labels round times, as many as fit (default). `points` sets each point in the middle of an equal step and labels every nth one, as a bar chart places and labels its categories, so a bar chart of the same days lines up with it.",
      timeZone:
        'The zone the axis and the default labels read times in, such as "UTC" for days counted in UTC. Defaults to the zone set with `setFormatTimeZone`, else the viewer\'s.',
    },
  },
} satisfies ComponentDocs;
