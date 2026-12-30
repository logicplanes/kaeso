# Layout

One edge per page. The components bring their own insets, so a page composed of them lines up without a margin of its own. Values: `../ai/tokens.md`.

## Where the edge is

| Page                                                                                      | Its edge                                                                                                                                                                               |
| ----------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Collections, tables, logs, dashboards, the playground (`PageHeader` over `AppFrame.Body`) | The panel's gutter. They fill the panel beside the sidebar at every width.                                                                                                             |
| Settings and forms (`AppFrame.Settings`)                                                  | The gutter of a 760px column centred in the panel beside the sidebar, open or collapsed. The title and every section move with the column, so the page keeps one left edge, inside it. |

A page to read, such as documentation, has no header: its title stands in its text, and `AppFrame.MenuButton floating` keeps the way back to a hidden sidebar at the panel's corner while the page scrolls.

The settings column centres in the panel, never in the window, and only beside the sidebar: where the sidebar gives way to the page's bar, it fills the panel on the panel's gutter, as a full-width page does. A settings page or a form never sits under a `PageHeader`: the header's title would stay on the panel's gutter while the form moves away from it, and the page would have two edges.

## The gutter

| Where                                         | Gutter                                                                                                                                            |
| --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| The content panel                             | 24px, and 16px below 640px: page header, toolbar, page body, lists, tables, the bar                                                               |
| The sidebar                                   | 8px; its rows and headings pad their content 8px, so icons, headings and the wordmark share one line 16px in                                      |
| The app sidebar                               | The rail's 36px tiles sit 8px in; the panel 8px, its rows, headings and title pad their content 8px, so icons and headings share one line 16px in |
| Settings groups, inset lists and inset tables | 20px inside the group                                                                                                                             |
| Dialogs, sheets and popovers                  | 20px at every width                                                                                                                               |
| Menus, selects and the command palette        | Their own inset (6px), with rows padded 10px; a popup is a surface, not part of the page                                                          |

## Boxes sit on the gutter

Every box starts and ends on the gutter. A box is anything whose edge you can see, at rest or under the pointer: a button, an input, a chip, a segmented track, a pill tab (the selected one is filled), the hover and selected fill of a list row or a table row, the hover fill of a group header or a disclosure, a settings group. Nothing bleeds into the gutter: it stays empty at every width, no fill touches the panel's edge, and no focus ring is cut off by a scroller.

Text inside a box is padded by the box: 12px in list rows, table cells, pill tabs, chips, group headers and disclosures. A page so has two vertical lines and no others:

- **The gutter**, where every box and every piece of plain text starts: the page title, headings, labels, descriptions, chart axes.
- **The gutter plus 12px**, where the text inside boxes starts: a row's title, a tab's label, a column's values.

A collapsible that is part of a form (`flush`) stands on the form's edges with its arrow, its hint and its fields, and its surface reaches 12px into the padding around the form. Text in a collapsible stands under its title, past the arrow, and so do the words of a list of rows, whose figures end under the hint. A collapsible within an open one draws no surface of its own.

A surface that already pads its content by the gutter, such as a dialog, a sheet, a content page (`AppFrame.Body padding="page"`) or a settings column, is the gutter: a list or a table inside it puts its rows on that padding instead of adding a gutter of its own.

The same holds at the right edge: the last box ends on the gutter, the last column's text 12px inside it.

A quiet button at the end of a line shows no box, so its word or its icon ends on the edge, not the room around it. The actions of a `Section` and the control of a `SettingsRow` do that by themselves; a line of your own says so with `data-line-end=""` on the element whose last child the button is, never with a negative margin.

## Where a layer stands

| Layer                                               | On a computer and a tablet                                                                                                                  |
| --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| A dialog, a question, a step, the search            | The middle of the window, in both directions, to the pixel. In a window too low for it, 24px stay free above and below and its body scrolls |
| A side sheet: a request, a key, a member            | Its edge of the page's card; beside a list it takes half of the window at most, so the next row stays in reach                              |
| A menu, a select, a picker, a date field, a tooltip | Beside its control, on the other side where there is no room                                                                                |
| A notice                                            | The foot of the window                                                                                                                      |

The component sees to it; a page never places a layer. Browser zoom only makes the window smaller, so the same holds there. On a phone a side sheet fills the screen, and all others but tooltips and notices come from its foot, as below.

A sheet's head holds what it shows: the name, under it the id, and at the end what can be done with it, one or two buttons and the rest in a menu. What ends a change, Cancel and Save, stands at its foot. Content that loads by itself puts both there with `Sheet.Actions` and `Sheet.Footer`.

A dialog's foot holds its two answers, Cancel and the button that names what it does, and at its start what else can be done. While something is missing the button is off; Enter then says what, beside the two. A dialog that only shows something has no foot: the close circle closes it.

## On a phone

A phone is a finger, and a screen narrower than 640px or, held sideways, lower than 480px (`hooks/use-phone.ts`, the variant `phone`; `foot` is one held upright). A small window of a desktop is none, and neither is a tablet: there an app with an `AppSidebar` keeps its rail, its 52px header, and menus, pickers and dialogs where they always are. What only needs room goes by the page's own width instead, such as a row on two lines.

On a phone held upright a page has one vertical line, the 16px gutter, and everything starts on it: the menu button's drawing, a section's heading, a chart, the text of a row.

- **The navigation fills the screen,** as a `PhoneNav`. A `Sidebar` that has none opens over the page as a sheet 320px wide, its first line on the line of the bar it covers, its pages named in words and a cross at its end.
- **One bar.** `PageHeader` is 48px high, as in any frame whose sidebar gives way: the menu button (a page that another one opened has its way back there, `AppFrame.BackButton`), the title over the project or area it belongs to (a settings page's title stands alone), and at most two controls. Nothing repeats the title below it. Tabs, filters and what stands as `top` over the content start 8px under it and scroll away with the page; the bar stays, with a hairline once something is under it. A settings page's first section or filters start 16px under it.
- **Lists run from edge to edge everywhere,** on settings pages too; only a settings' rows keep their card.
- **No line starts with a separator.** Where facts joined by " · " may wrap, a no-break space ties the dot to the word before it.
- **No box in a box.** A section gives up its frame and its padding; room parts it from the next one. Rows run from edge to edge, so a press fills the screen's width, and their rule starts with their text.
- **A row has two lines on both sides:** a name over what tells it apart, a figure over its date. A table keeps its columns only where comparing them is the point.
- **The filled button shows its icon alone,** and what else the page can do waits behind "…", or stands there itself when it is one thing. What ends a line ends on the gutter with its words or its drawing, not with the empty box around them.
- **One bar for filters.** The search and one button that brings the rest up as a sheet.
- **A chart takes the whole width,** its values on their lines inside the plot.
- **A settings row's field stands under its text,** edge to edge, whether one types in it or chooses from a list; a switch, a button or a value stays at the row's end.
- **Everything that opens comes from the foot of the screen:** a menu, a select, a picker, a popover, a dialog. Its head says what it is and drags it away; Escape, a press outside and, with `closeTopLayer`, the back gesture close it too, and it stands on the keyboard, never under it.

The components do this by themselves; a page chooses what goes into a row and which action stays. An app that wants its menus, selects and popovers beside their button on a phone too says so once: `<ThemeProvider sheetsOnPhone={false}>`.

## Exceptions

- **Text in running text.** A link or an inline copyable value inside a sentence keeps its 2 to 4px of hit padding around the text. It is part of the line, not a box.
- **Controls inside a box on the gutter.** Inside a box that already sits on the gutter, such as a table's header cell, a settings group's header or a banner, a control may use that box's own padding and keep its label on the box's text line: a column's sort button keeps its label on the column's edge.
- **A quiet button at the end of a heading's line.** Its word ends on the line's edge, where everything under it ends, and only its hover fill reaches 12px beyond (`PageHeader`'s and `Section`'s `actions`, a dashboard card's, a settings row's control). A quiet icon there ends on it with its drawing.
- **Pane dividers.** Hairlines that split the panel into panes, such as the playground's columns, run from edge to edge; each pane keeps the gutter inside it.
- **The wordmark** sits 16px in on the sidebar's content line, and 28px in and down on sign-in screens. On the phone bar it sits on the page's 16px gutter, so it stays on its line when the navigation opens over it (an app with places gives that spot to the sidebar's switcher, `AppFrame`'s `phoneLead`, whose avatar stands on the gutter, its box reaching 12px beyond), and on a sign-in screen narrower than 640px on the form's 16px gutter, like everything under it.

## Vertical rhythm

- The page header is 52px and the toolbar under it 48px. Neither draws a line until content scrolls under them; then a hairline at the foot of the band shows where the page goes on.
- The sidebar's list does the same at both ends: its line sits at the foot of everything fixed above the list, under the search when there is one and never between it and the switcher, and at the top of the foot. It never touches a control.
- A list or table starts 8px under the toolbar (`AppFrame.Body padding="list"`); a content page 16px under the header (`padding="page"`).
- List rows are 44px (36px compact, 56px with a second line); table rows 40px, 56px with a second line; group headers 36px, with 16px above every one after the first.
- A row's height never depends on its content: badges, pills and avatars fit inside it.
- A settings page begins with its content, 32px under its title: no sentence stands between them, and what adds to a list stands at the right end of the row above that list (`Toolbar`'s `action`, or a `Section`'s `actions`).
- On a settings page every card has a heading, on a line of 32px with the action at its end, both on one middle line and 12px above the card; where the page has parts, the choice between them (`Tabs variant="pill"`) is that first line, and filters are fields on a line of their own under it. 40px part a card from the next heading, without lines between them, and a sentence about a section stands under its card. A list with nothing in it is one card (`Empty size="card"`) with the action that adds the first, which then stands nowhere else. A row is 48px with a title alone and 60px with a description, and every control ends on one line at the right.
- In a sheet the parts stand 32px from each other (`gap-32` around `Section`s with `spacing="none"`) and a heading 12px above its content, with or without a button beside it.
- Facts about one thing (`KeyValue`) stand in rows of 32px without lines, and all their values start on one edge: the column of labels is a share of the width, so the lists of a sheet share it. A value shows whole; nothing is cut to keep a row low.
- An action on a section's rows stands on the heading's line at the right, as a quiet icon, and in the middle of both where a description stands under the heading; one that belongs to a single row stands in that row.
- In settings rows lists to choose from are 240px wide, 120px in a group whose choices are all one short word (`fields="narrow"`), and never as wide as the chosen word. What can only be read is plain grey text (`value`), without a frame or a colour.
- A card of a dashboard has one way to the rest at the end of its heading's line: "All 7", with the number there and not in the heading, so the heading stands still while the rows load; the page's name where that page is called something else ("Audit log"). Its cards end together in a row and a short list leaves room at its foot; where they stand one under the other, it ends with its last row.
- A ranking's bar lies behind the name and ends before the figures: they stand on clean ground in columns, and the largest row is a bar like the others, not a chosen row. A row that leads to a page is a link.

## Numbers and truncation

- Numeric columns are right-aligned and use tabular figures, so digits line up from row to row.
- A column is wide enough for its header in every language, and for the values people compare: a provider's name, a status, a cost. Truncate only what is long by nature (ids, messages, user agents), and show the whole value on hover.
- On a phone, drop columns before truncating the ones that stay, or fold them into rows of two lines.
