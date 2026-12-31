# Icons

Kaeso's own icon set, one icon per Kaeso concept. The same idea always looks the same. Every name: `../ai/icons.md`.

## Vocabulary

Use the names, not the icons: `icons.key` always means a key, `icons.model` a model. What each stands for is in the list, in `iconMeanings` and on the page of `Icon`, where one searches by meaning. If no name says what you mean, add one; never borrow another's because it looks right: a tick in a circle says "it worked", so it is no picture for a page. Import `icons` from `@logicplanes/kaeso-ui` and pass one to a component's `icon`, `leadingIcon` or `trailingIcon`, or to `<Icon icon={icons.key} size="md" />`. Sizes: `sm` (16px) beside text, `xs` (14px) in a small mark or a control of 24px, `lg` (20px) in a control of 48px, in a phone's menu and over an empty list, `xl` (24px) over an empty page; `md` (18px) in a control of 40px and in tiles.

A single drawing comes from `@logicplanes/kaeso-ui/drawings`. Draw it with `Icon`, which sets the line; in an `<svg>` of your own it needs `fill="none"` and a stroke. A filled shape of your own, passed as an `icon`, says so itself: `["path", { d: "…", fill: "currentColor", stroke: "none" }]`.

## Rules

- An icon accompanies a word or names a button that has an accessible label. Decorative icons are hidden from assistive technology.
- No decorative icons: empty states, dialogs and badges carry words, not symbols. An empty page or sheet may show the icon its place has in the navigation, small and without a tile above the words, so it still reads as that place. So may a page's empty list (`List` with `empty`). Under a table's head (`DataTable` with `empty`) there is none: the columns already say what the place holds.
- Icons sit quieter than their label (text secondary) and take the label's color when active.
- Stroke icons next to text are centered on the cap height, not the box.
- Every icon is a drawing on one 16px grid: an even line with round ends, generous corners and few shapes, a detail floating inside its outline rather than touching it. The line is 1.2 to 1.5px at every size, the weight of the medium text beside it; `Icon` sets it, never the drawing.
- The selected page's icon is filled: `Sidebar.Item active` does it, elsewhere `filled`. The same drawing gives both forms: a shape marked `body` is filled, one marked `cut` is cut out of it, and the rest stay lines. An icon that is only lines gets a heavier line. The filled form means "you are here", never emphasis.
- Only these icons appear in Kaeso, in its apps for desktop too: no system symbols, no icon font, no arrow typed as a character where an icon belongs. Native code takes them as SVG files: in the repository, `pnpm build:packages` and then `pnpm --filter @logicplanes/kaeso-ui icons:svg --out <dir>` write them.
- A new icon is drawn for Kaeso in `src/icons/drawings/`, on this grid and in this manner, never taken or traced from another set. The one drawing of someone else's is GitHub's mark, `icons.github`, for links to GitHub.
- An icon that changes with state, as Copy turns to Copied, cross-fades: the old one shrinks to a quarter and blurs out while the new one grows in, in `--k-duration-swap`; with reduced motion only the opacity changes. `Icon` does it whenever its `icon` changes after the first render.
- Where the system sets the colors (forced colors) an icon has the color of the text around it, whatever color it was given; `Icon` sees to that.
