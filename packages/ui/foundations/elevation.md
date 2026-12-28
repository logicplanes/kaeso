# Elevation

Kaeso Vanguard is flat. Structure is hairlines; depth comes from tone first, and only what floats above the page casts a shadow. Values: `../ai/tokens.md`.

## Levels

| Utility          | Use                                                                                   |
| ---------------- | ------------------------------------------------------------------------------------- |
| `shadow-ring`    | A hairline inside the edge: provider tiles, what can only be read.                    |
| `shadow-frame`   | A hairline outside the edge, for content that reaches it: previews, embedded screens. |
| `shadow-control` | Secondary buttons, inputs, selects: a hairline ring, no drop shadow.                  |
| `shadow-segment` | The raised item inside a segmented track.                                             |
| `shadow-panel`   | A panel set apart on a band, and the app frame's content beside its sidebar.          |
| `shadow-raised`  | Menus and popovers.                                                                   |
| `shadow-dialog`  | Dialogs, sheets, the command palette.                                                 |
| `layer-tone`     | In dark, the surface of a layer and all that stands on it: one step lighter.          |
| `shadow-toast`   | The toast capsule.                                                                    |
| `image-outline`  | Pictures: 1px of pure black or white at 10% inside the edge, in the picture's shape.  |

## Rules

- Never a CSS border on a control: rings are box-shadows, so they never change the box size.
- A hairline is the same on all four sides. Controls and small marks draw it inside their own edge, so a scroller or a truncating table cell never cuts a side off; cards, tables and overlays, whose content reaches their edge, draw it outside, opaque and above their shadow. No top light on the page: a highlight along one edge reads as that side drawn thicker.
- Nothing that sits on the page casts a shadow, and no fill has a gradient or a highlight: primary and danger buttons are flat ink and flat red.
- In light mode a near and a wide, quiet shadow under a hairline carry an overlay's lift. In dark mode they disappear into black: a plate lies one step lighter than the page's cards (`layer-tone`), with a lighter ring and 1px of light along its upper edge. A sheet as tall as the window keeps the cards' surface, or it would be the largest grey area on the screen.
- A picture takes `image-outline`, never a ring: a grey line on a photo reads as dirt on its edge, while a translucent one deepens whatever colour the edge already has. Logos and transparent art take none.
- One overlay level at a time. A menu inside a dialog uses the raised level, not a deeper one. A dialog that opens over a dialog dims that one and lets it step back; the page is never dimmed twice.
- The dim says "this first" and no more: 12% in light and 50% in dark, for dialogs and sheets alike, so the page stays recognisable behind them.

## Lines

Room parts first, tone second, a line last. A line has one source each time:

| Where                                       | Use                                                                                                                                 |
| ------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| Between two things, as something of its own | `Separator`: faint between parts of one thing, `tone="default"` between regions, `label` for "or".                                  |
| The edge of a box that is there anyway      | `hairline-t`, `hairline-b`, `hairline-l`, `hairline-r`; `hairline-b-strong` and `hairline-t-strong` where content scrolls under it. |
| Between rows                                | Nothing of yours: `List`, `DataTable`, `Table` and `SettingsGroup` bring them.                                                      |
| Between groups of a menu                    | `Menu.Separator`, which is room and draws no line.                                                                                  |
