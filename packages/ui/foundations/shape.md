# Shape

Kaeso Vanguard: pills for everything on one line, cut plates for everything that holds something. A container's corners are rounded by a few steps (4 to 20px), so a pill reads as a control and a plate as a surface at a glance. Values: `../ai/tokens.md`.

## Radii

| Utility                                   | Use                                                                     |
| ----------------------------------------- | ----------------------------------------------------------------------- |
| `rounded-pill`                            | Every single-line control: buttons, inputs, selects, tabs, tags         |
| `rounded-panel`                           | The content panel of the app frame                                      |
| `rounded-menu`                            | Menus and listbox popups                                                |
| `rounded-item`                            | Rows inside menus and lists, as in the sidebar                          |
| `rounded-popover`                         | Popovers and hover cards                                                |
| `rounded-dialog`                          | Dialogs and the command palette                                         |
| `rounded-sheet`                           | Sheets                                                                  |
| `rounded-group`                           | Settings groups                                                         |
| `rounded-well`                            | Code wells, preview frames and image thumbnails                         |
| `rounded-tooltip`                         | Tooltips that wrap; a single-line tooltip is a pill                     |
| `rounded-palette`, `rounded-palette-item` | The command palette and its rows                                        |
| `rounded-sidebar`                         | Sidebar rows and the sidebar's icon buttons: full-width rows are plates |
| `rounded-checkbox`                        | Checkboxes                                                              |
| `rounded-org`                             | Organization avatars                                                    |
| `rounded-kbd`                             | Key caps                                                                |
| `rounded-code`                            | Inline code                                                             |
| `rounded-bar`, `rounded-cell`             | Bars in charts, heatmap cells                                           |
| `rounded-avatar`                          | Small square marks                                                      |
| `rounded-field`                           | Token fields that wrap                                                  |
| `rounded-textarea`                        | Textareas                                                               |
| `rounded-cell-lg`                         | One-time code cells                                                     |
| `rounded-tooltip-lg`                      | Not used by tooltips any more; use `rounded-tooltip`                    |
| `rounded-frame`                           | An app frame embedded in a page                                         |
| `rounded-toast`                           | A toast that wraps                                                      |

## Corners over the page

Whatever lies over the page has one of three corners, so a menu, a dialog and a phone's sheet are one family:

| Corner | Use                                                                                                           |
| ------ | ------------------------------------------------------------------------------------------------------------- |
| 8px    | A row in a list, and a tooltip that wraps: `rounded-item`, `rounded-palette-item`, `rounded-tooltip`          |
| 14px   | What hangs on the control that opened it, and toasts: `rounded-menu`, `rounded-popover`, `rounded-toast`      |
| 20px   | What takes the page's place: `rounded-dialog`, `rounded-sheet`, `rounded-palette`, and every sheet on a phone |

## Concentric corners

An inner corner is the outer corner minus the inset, so curves stay parallel. A 14px menu with a 6px inset holds 8px rows; a 16px frame with an 8px inset holds an 8px panel.

## Rules

- A pill is a perfect stadium: its radius is at least half its height.
- Nothing mixes shapes: a square button never sits next to a pill.
- No decorative cards. Content sits on the panel, divided by hairlines; only the surfaces above it, and the flat plates that hold a figure, code or a picture, have corners of their own.
- Plates on the page are cut, not soft: never a corner above 16px. Only what lies over the page goes to 20px.
