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
| `rounded-group`                           | What stands on the page: groups, cards, banners, code, figures          |
| `rounded-well`                            | What lies in a plate, and pictures: thumbnails, a node of a route       |
| `rounded-tooltip`                         | Tooltips: one line is as high as the corner is round, so it is a pill   |
| `rounded-palette`, `rounded-palette-item` | Not used any more; use `rounded-dialog` and `rounded-item`              |
| `rounded-sidebar`                         | Sidebar rows and the sidebar's icon buttons: full-width rows are plates |
| `rounded-checkbox`                        | Checkboxes                                                              |
| `rounded-org`                             | Square avatars from 28px: organizations, projects, service accounts     |
| `rounded-kbd`                             | Key caps                                                                |
| `rounded-code`                            | Code in a sentence, badges                                              |
| `rounded-bar`, `rounded-cell`             | Bars in charts, heatmap cells                                           |
| `rounded-avatar`                          | Small square marks, and square avatars up to 24px                       |
| `rounded-field`                           | Fields that grow: textareas, tag fields, the prompt box                 |
| `rounded-textarea`                        | A provider's tile at 40px                                               |
| `rounded-cell-lg`                         | One-time code cells                                                     |
| `rounded-tooltip-lg`                      | Not used any more; use `rounded-tooltip`                                |
| `rounded-frame`                           | An app frame embedded in a page                                         |
| `rounded-toast`                           | A toast that wraps                                                      |

## Corners over the page

Whatever lies over the page has one of three corners, so a menu, a dialog and a phone's sheet are one family:

| Corner | Use                                                                                                                                  |
| ------ | ------------------------------------------------------------------------------------------------------------------------------------ |
| 8px    | A row in a list: `rounded-item`                                                                                                      |
| 14px   | What hangs on the control that opened it, tooltips and toasts: `rounded-menu`, `rounded-popover`, `rounded-tooltip`, `rounded-toast` |
| 20px   | What takes the page's place: `rounded-dialog`, `rounded-sheet`, and every sheet on a phone                                           |

## Concentric corners

An inner corner is the outer corner minus the inset, so curves stay parallel. A 14px menu with a 6px inset holds 8px rows; a 16px frame with an 8px inset holds an 8px panel.

## Rules

- A pill is a perfect stadium: its radius is at least half its height.
- Nothing mixes shapes: a square button never sits next to a pill.
- No decorative cards. Content sits on the panel, divided by hairlines; only the surfaces above it, and the flat plates that hold a figure, code or a picture, have corners of their own.
- Plates on the page are cut, not soft: never a corner above 16px. Only what lies over the page goes to 20px.
