import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  DataTable: {
    description:
      "A table for many rows: sorting, selection, loading and empty states, more rows on demand, and virtual scrolling for long lists. Its head stands on a rule in the strong line colour and every row a hairline at its foot, the same length; a row's hover and selected fill is square and sits under that hairline. One tab stop: the arrows move between rows and header buttons, Right reaches a row's controls, Shift with Left or Right resizes a column from its header, and a header's context menu widens, narrows or resets it.",
    props: {
      activeRowId: "The id of the row whose detail is open, in a sheet beside the table: it keeps the selected fill and is marked aria-current.",
      "aria-label": "The table's accessible name.",
      "data-force-row": "Force a state on the first row for state matrices: hover, pressed, focus.",
      columns: "The columns, as TanStack Table column definitions.",
      data: "The rows.",
      density: "How much room each row gets.",
      empty:
        'What to show when there are no rows: an `Empty` with the page\'s own sentence, such as "No requests yet" or, behind filters, "No requests match" with Clear filters. The table keeps its head over it. On a page it draws four faint, still rows in its own columns around it, so the first real row lands where the first faint one was; in a card it is the card\'s one row, a quiet line. Without it the table says "No rows".',
      error:
        "The rows failed to load: the table says so where its rows would be and offers Try again (`onRetry`), or, without it, says to reload the page. A string names what failed (\"Requests couldn't load\") and becomes the title; the gateway's message stays in the toast where the request fails.",
      freshRowIds: "Rows that just arrived (a live list): each shows a fill that fades out over a second.",
      getRowId: "Returns a row's stable id, for selection and keys.",
      hasMore: "Whether more rows can be loaded.",
      loading: "Shows skeleton rows while the first page loads.",
      loadingMore: "Shows that more rows are loading.",
      manualSorting: "Sorting happens on the server: the data arrives sorted.",
      onHiddenColumnsChange: "Called with the ids of the columns left out at the table's width, so a kept column can show what they held.",
      onLoadMore:
        "Called to load the next rows. When Load more asked for them, focus moves to the first new row once they arrive; screen readers hear how many came.",
      onRetry: "Shows a Retry button when loading failed.",
      onRowClick: "Called when a row is clicked; rows then show that they can be opened.",
      onSelectionChange: "Called with the selected rows.",
      onSortingChange: "Called with the new sort order.",
      ref: "A ref to the outer element.",
      rowOpens: "Whether a row can be opened, where some can't, such as one that sums up the rest; every row can if left out.",
      rowMenu: "Items for a row's context menu (right-click).",
      selectable: "Adds a checkbox to every row, named after the row's first text column; Space, Shift with the arrows and ⌘A select from the keyboard.",
      canSelectRow: "Whether a row can be selected; a row that can't keeps a disabled checkbox, and select all skips it.",
      selection: "The selected rows, when you control them.",
      sorting: "The sort order, when you control it.",
      listOnPhone:
        "On a phone the column headings are read only by screen readers, for a table whose cells there hold two lines that need no heading, such as a request over its time. Its columns can't be sorted there, so offer the order elsewhere.",
      stickyFirstColumn: "Keeps the first column in view while scrolling sideways.",
      virtualizeAbove: "Above this many rows (50), only the visible rows are rendered.",
    },
  },
} satisfies ComponentDocs;
