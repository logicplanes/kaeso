import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  List: {
    description:
      "Things people look through and act on, one to a row: keys, limits, members. Rows of 44px on the panel (48px in a card, 56px with a second line), each parted from the next by a hairline, with a square fill under it on hover and selection and its metadata on the right. Only a row that `onOpen` opens, or that a click selects, shows the hand and answers a press. A group's title is as large as the rows' and in full ink. On a phone a row runs from edge to edge in two lines: the title over its subtitle, and at its end the metadata over the date; with `stackOnPhone` or `wrapSubtitle` the metadata takes a line of its own under the text instead. An ARIA grid of one-cell rows with one tab stop: arrows move between rows, Space selects, Enter opens, the right arrow reaches a row's actions and Escape comes back. A row's text can be selected and copied; a click that selects text doesn't open the row.",
    props: {
      activeRowId: "The id of the row whose detail is open, in a sheet beside the list: it keeps the selected fill and is marked aria-current.",
      "aria-label": "The list's accessible name.",
      "data-force-row": "Force a state on the first row for state matrices: hover, pressed, focus.",
      collapsed: "The ids of the folded groups, when you control it, such as to remember what someone folded.",
      columnWidth:
        "How wide the column of the items' `column` is, in pixels (200): as wide as its longest value needs, up to about 280. A value that may be longer is a `Text` with `truncate`. The title keeps the rest, and from where that would be too little the value stands under it.",
      density:
        "How much room each row gets. `comfortable` is for people, servers and events: 64px rows with the subtitle under the title and room for a 32px avatar.",
      empty:
        "Shown when there are no rows and the list isn't loading, usually an `Empty` with the page's sentence. On a page the list draws four faint, still rows of its own shape around it, so the place reads as itself and the first real row lands where the first faint one was; in a card it is the card's one row, a quiet line; in a sheet or a dialog it stands alone.",
      ghost:
        "The shape of the faint rows behind `empty`, like the real rows: a second line of text (`subtitle`, on by default), how many badges (`meta`), a date (on by default), a picture before the title (`leading`), a control at the end (`end`) and marks in the groups' heads (`marks`). `false` leaves them out. The rows drawn while the list loads have the same shape.",
      groups:
        "…rows under group headers, each with the number of its rows; `count: false` leaves the number out where the title says it. A group with a mark (`leading`) has a line of its own that folds wherever it is pressed, with its `state`, its figure over the rows' dates and one control over theirs.",
      hasMore: "Whether more rows can be loaded.",
      headings:
        'Column headings above the rows on a line like a table has, for a list whose metadata is bare figures (a context window, a price, a month): one for the title, one laid out like a row\'s `meta`, one for its `column`, one for the date, one for the control at its `end`. A phone shows them only with `phone`, one line that names the title and what the figure at the end of its rows is, such as "Cost, 30 days".',
      idWidth: "A fixed width for the id column when ids differ in length, so titles align. By default the id takes its own width.",
      inset:
        "Draws the rows on a raised surface of their own, as in a settings section; inside `AppFrame.Settings` lists already do. Pass it where a short list stands alone, such as under a sign-in form's field.",
      items: "Rows without groups, or…",
      loading:
        "Loading rows shaped like `ghost`, under the headings' line when the list has `headings` and a group header's shape when it has groups, while the rows aren't known yet.",
      loadingMore: "Shows that more rows are loading.",
      onCollapsedChange: "Called with the ids of the folded groups when one is folded or opened.",
      onLoadMore:
        "Called to load the next rows. When Load more asked for them, focus moves to the first new row once they arrive; screen readers hear how many came.",
      onOpen: "Called when a row is opened with a click or Enter. Enter with ⌘ or Ctrl is left to the surrounding form.",
      onSelectedChange: "Called with the selected rows; rows then get checkboxes.",
      fillSelected:
        "Whether a selected row is filled (on). Turn it off where most rows are ticked and the ticks say it already, as in a dialog that asks what to take; the row under the pointer keeps its fill.",
      wrapTitle:
        "Lets a title that is a `Text` without `truncate` take a second line on a phone, for sentences people choose by; a name keeps `truncate` and stays on one.",
      selectOnLeading:
        "With `selectable`, the checkbox takes the place of a row's `leading` while it is wanted, so the rows start where every other list's do instead of beside an empty column. On a touch screen, where it always stands, it is drawn instead of `leading`.",
      selectable: "Selection: checkboxes appear on hover, and on every row once something is selected.",
      selected: "The ids of the selected rows.",
      selectionActions: "Actions in the floating selection bar.",
      selectionBar:
        "The floating selection bar; off where the host shows the count itself, as in a dialog. Rows reached with the arrow keys scroll clear of it.",
      wrapSubtitle: "Lets a subtitle under its title wrap instead of ending with an ellipsis, for descriptions people read in full.",
      keepSubtitle: "Keeps a subtitle beside its title whole, such as the end of a key; a title too long for the row ends with an ellipsis instead.",
      stackOnPhone: "On a phone the metadata takes a line of its own under the text, for a meter or several badges that need the row's width.",
      virtualizeAbove: "Virtualize above this many rows (100).",
    },
  },
  SelectionAction: {
    description: "An action pill for the selection bar, drawn like the toast's action. `danger` colors the label for destructive actions.",
    props: {
      children: "The action's label.",
      danger: "Marks a destructive action.",
      icon: "The action's icon.",
      onClick: "Called when the action is chosen.",
    },
  },
} satisfies ComponentDocs;
