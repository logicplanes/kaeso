import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  List: {
    description:
      "The console list: 44px rows on the panel (48px in a card, 56px with a second line), each with a hairline at its foot from gutter to gutter as kaeso.app lists its rows and a square fill under it on hover and selection, metadata on the right, keyboard-first. On a phone a row runs from edge to edge in two lines: the title over its subtitle, and at its end the metadata over the date; with `stackOnPhone` or `wrapSubtitle` the metadata takes a line of its own under the text instead. An ARIA grid of one-cell rows with one tab stop: arrows move between rows, Space selects, Enter opens, the right arrow reaches a row's actions and Escape comes back. A row's text can be selected and copied; a click that selects text doesn't open the row.",
    props: {
      "aria-label": "The list's accessible name.",
      "data-force-row": "Force a state on the first row for state matrices: hover, pressed, focus.",
      density:
        "How much room each row gets. `comfortable` is for people, servers and events: 64px rows with the subtitle under the title and room for a 32px avatar.",
      empty:
        "Shown when there are no rows and the list isn't loading, usually an `Empty` with the page's sentence. On a page and in a card the list draws faint, still rows of its own shape around it (four on a page, three in a card), so the place reads as itself and the first real row lands where the first faint one was; in a sheet or a dialog it stands alone.",
      ghost:
        "The shape of the faint rows behind `empty`, like the real rows: a second line of text (`subtitle`, on by default), how many badges (`meta`), a date (on by default) and a picture before the title (`leading`). `false` leaves them out.",
      groups: "…rows under group headers.",
      headings:
        'A quiet row of column headings above the rows, for a list whose metadata is bare figures (a context window, a price, a month): one for the title, one laid out like a row\'s `meta`, one for the date. A phone shows them only with `phone`, one line that names the title and what the figure at the end of its rows is, such as "Cost, 30 days".',
      idWidth: "A fixed width for the id column when ids differ in length, so titles align. By default the id takes its own width.",
      inset:
        "Draws the rows on a raised surface of their own, as in a settings section; inside `AppFrame.Settings` lists already do. Pass it where a short list stands alone, such as under a sign-in form's field.",
      items: "Rows without groups, or…",
      loading: "Loading rows shaped like items, under a group header's shape when the list has groups, while the rows aren't known yet.",
      onOpen: "Called when a row is opened with a click or Enter. Enter with ⌘ or Ctrl is left to the surrounding form.",
      onSelectedChange: "Called with the selected rows; rows then get checkboxes.",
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
