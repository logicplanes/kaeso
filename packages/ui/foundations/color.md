# Color

A monochrome interface on pure white and pure black. Color appears only in data, in small status marks next to a word, in highlighted code, and in a release's accent beside an announcement's words. Values: `../ai/tokens.md`.

## Neutrals

Two tint-free ramps. Components use the role names, never a step, so both themes are designed rather than inverted.

| Role             | Use                                                                                       |
| ---------------- | ----------------------------------------------------------------------------------------- |
| `bg-panel`       | The brightest surface: pure white, pure black. Content lives here.                        |
| `bg-chrome`      | A quiet band beside the panel where a page needs one; the frame itself is one ground.     |
| `bg-side`        | The panel of an app sidebar, between the frame's ground and the page.                     |
| `bg-raised`      | Controls, menus, popovers: a surface above the panel.                                     |
| `raised-hover`   | A raised control under the pointer: secondary buttons, list items.                        |
| `raised-pressed` | A raised control while it is pressed.                                                     |
| `fill-1`         | Quiet fills: inputs at rest, code wells, group headers.                                   |
| `fill-2`         | Pressed on the page; hover on a quiet fill or the frame; a chosen row or tab.             |
| `fill-3`         | A chosen row or tab under the pointer; the chosen row on the frame.                       |
| `fill-over-1`    | Hover of a quiet button: `fill-1` from the page, seen through, so it shows on any ground. |
| `fill-over-2`    | The same pressed, open or on: `fill-2` from the page, seen through.                       |
| `line-subtle`    | Separators inside groups.                                                                 |
| `line`           | Rings around controls and groups.                                                         |
| `line-strong`    | Hovered rings, fields in a bar or a settings row, table header rules.                     |
| `text`           | Titles, labels, values.                                                                   |
| `text-secondary` | Descriptions, metadata, icons at rest.                                                    |
| `text-tertiary`  | Placeholders, and what says nothing by itself: a dash, never, none.                       |
| `text-disabled`  | Disabled labels.                                                                          |
| `ink`            | The primary button and selected marks.                                                    |
| `ink-hover`      | The primary button under the pointer.                                                     |
| `ink-pressed`    | The primary button while pressed, or while its menu is open.                              |
| `focus`          | Keyboard focus rings.                                                                     |

## Status

Success, warning, danger and info are marks, never surfaces: a colored word, a badge's tint, the icon before a banner's words, the destructive button. Amber means look soon, red that something failed or will be lost, green that it works now, blue that there is news; how something simply is stays grey. A banner itself is a flat plate in every tone. Each has a solid, a `-text` and a `-tint` variable. A status is always readable without its color. A badge without a color says what kind a thing is; it has one look, so its box never means anything the word doesn't. Figures stand as text, not in a badge. In a list or a table the state every row should have is grey, whatever good word it is ("Connected", "Called", "On"), so amber and red stand out; good is green only where somebody asks whether it works, such as a service or an update. The danger fill is `#dc2626` in both themes, so white text on it passes AA.

## Code

Highlighted code has its own palette, used only inside `CodeBlock`, `DiffView` and the code blocks of `Markdown`: calm, deep colours in light mode and soft ones in dark, each at least 4.5:1 on the code well, on a highlighted line and on a diff line. Components never colour interface text with it. `JsonView` shows data one reads, not code: names grey and what they say in ink, as in `KeyValue`; it takes only `constant` for numbers, `true`, `false` and `null`, and `punctuation`.

| Role          | Colours                                                                     |
| ------------- | --------------------------------------------------------------------------- |
| `keyword`     | `const`, `def`, `if`, `return`, SQL verbs, Dockerfile instructions          |
| `string`      | Strings, template and f-strings, heredocs, YAML and `.env` values           |
| `constant`    | Numbers, `true`, `false`, `null`, escapes, CSS units, command-line flags    |
| `comment`     | Comments, in italic                                                         |
| `function`    | Function and method names, shell commands, Markdown headings and links      |
| `type`        | Types, classes, namespaces, INI and TOML sections                           |
| `property`    | Object, JSON and YAML keys, TOML, INI and `.env` keys, HTTP headers, fields |
| `tag`         | HTML, XML and JSX tags                                                      |
| `attribute`   | Attributes, CSS selectors, decorators, annotations, preprocessor lines      |
| `variable`    | Shell, PHP, Ruby, PowerShell, SCSS and GraphQL variables                    |
| `punctuation` | Brackets, operators, separators, a shell session's prompt                   |
| `inserted`    | Added lines of a diff                                                       |
| `deleted`     | Removed lines of a diff                                                     |

Each role is a `--k-code-<role>` variable and a `text-code-<role>` class. In high-contrast mode comments and punctuation take the text colour.

## Data

Eight series in a fixed order, balanced in lightness so none shouts. Things people name, such as projects, take one of ten swatches instead and keep it in every chart, legend and tile: `--k-swatch-1` to `--k-swatch-10`, given out in order (by creation, for projects), so the first few differ in lightness as well as hue and stay apart for every kind of colour vision. A tile's letter takes `--k-swatch-<n>-ink`, white or black by the swatch's luminance, so it keeps 4.5:1 on every swatch in both modes. Token kinds always take the same series: input blue, output emerald, cache read a soft blue edged in input's blue, cache write amber, reasoning violet. A soft tint is too faint to stand on the panel alone, so it always carries a 1px edge in its series colour. Partial periods draw faint and dashed: a line in its own colour, a bar in one grey outline around the whole stack, which the legend names. Marks thinner than 2px use a darker shade in light mode to keep 3:1.

What runs out, such as a budget, turns amber from 80%, whatever its alerts, and red only where something is refused at its end.

## Rules

- The interface is monochrome. A color that is not data, status, highlighted code or a release's accent is a bug.
- A release's accent is one hue, its artwork's (`releaseArtHue`), drawn in the mode's shades (`--k-accent-*`): tinted on a light card, lit on a dark one. It stays beside the words; they keep a flat surface.
- A status mark sits next to a word or an icon; color alone never carries meaning.
- Dark mode is designed on its own: the panel is the darkest surface, controls are lifted with a ring, and weights render twenty units lighter.
- Lines are rings drawn with box-shadow, one device pixel, and rarer than space or tone.
