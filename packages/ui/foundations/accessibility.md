# Accessibility

Every component works with a keyboard, a screen reader, a coarse pointer and the system's contrast and motion settings. Keep it that way when you compose them.

## Foundations

- Behavior comes from Base UI: roles, states, focus management and keyboard interaction follow the WAI-ARIA practices.
- **Targets**: nothing interactive is smaller than 32px; a control drawn smaller (a 24px chip action) still takes a 32px hit area (`tap-target`). With a coarse pointer, hit areas grow to 44px and rows and menu items grow to 44px tall; the rows of a `Sidebar` and of a `SiteNav`, which stand close under each other in long lists, to 36px and 40px. A row that scrolls sideways keeps room for its controls' hit areas (`tap-room`), since its overflow would cut them. A link inside running text keeps its own line's height, so it never reaches over the link on the next line; WCAG exempts targets in a sentence.
- **Text**: 14px base, 12px minimum. Every text and background pair is measured against WCAG 2.2 (4.5:1 for text, 3:1 for large text and essential graphics).
- **Fields in a settings row**: the row names the control and the field shows its value, so at rest it is ringed as quietly as the buttons beside it (`line-strong`). Pointed at, it gets the field line (3:1), typed in the ink ring, and with `prefers-contrast: more` the field line at once. Everywhere else a field keeps its 3:1 ring at rest.
- **Zoom stays with the person**: with a coarse pointer, every field's text is at least 16px, so a phone never zooms the page when a field takes focus, and a quick second tap on a control is a tap, not a zoom. Pinch zoom always works; never set `maximum-scale` or `user-scalable=no`.
- **Color is never alone**: every status carries a word or an icon.

## Focus

Focus rings are 2px, follow the control's shape, and appear for keyboard focus only, so a clicked control never looks stuck. Focus never changes a control's size. Dialogs and sheets trap focus and return it to their trigger when they close. A dialog opens on its first field; without one, on its primary action, or on the safe action (Cancel, Back) when the primary one destroys; never on the dialog box. A collection is one tab stop: arrows move inside it, and Tab leaves it. Every app frame starts with a skip link to its content.

## Keyboard

Each component's keys are in the registry and on its page. Across the library:

| Key                   | Action                                                                    |
| --------------------- | ------------------------------------------------------------------------- |
| Tab, Shift Tab        | Move between controls                                                     |
| Arrow keys            | Move within a group: menu items, tabs, segments, list rows, toolbar items |
| Enter, Space          | Activate                                                                  |
| Escape                | Close the overlay, clear the selection                                    |
| ⌘K                    | Command palette                                                           |
| [                     | Collapse or expand the sidebar                                            |
| Space, Page Down, End | Scroll the page, while nothing in it has the focus                        |

## Screen readers

Icon-only buttons require an accessible name; their tooltip repeats it. A control without a visible label takes `aria-label`. Toasts are status messages, errors are alerts; an error, or a toast with an action such as Undo, stays until it is dismissed. A tooltip that says more than its control's name is also the control's description. A finger opens a tooltip only where a press does nothing else (a badge with a reason, a cut text, a control that is off), so on a control that is on, what one needs never stands in its tooltip alone. Loading regions are marked busy. Charts have a text summary and a table view.

## Preferences

- `prefers-reduced-motion`: transforms are removed; only opacity changes.
- `prefers-contrast: more`: rings use the strong line and secondary text becomes primary.
- `prefers-color-scheme`: the system theme is the default.
- `forced-colors: active`: rings drawn as shadows disappear, so every control and raised surface gets a 1px system-colour outline instead, keyboard focus a 2px `Highlight` outline, selected and current items a 2px `Highlight` outline, and highlighted rows a `Highlight` fill. Data colours that carry meaning keep their colour (`data-mark`); lines drawn as fills use `forced-line`.

## On paper

- Paper is light: in print the tokens hold their light values whatever theme is chosen, so a component needs no print style of its own for its colors.
- Browsers leave backgrounds out. What says something by its fill keeps it: data colors (`data-mark`), the track of a bar, checkboxes and switches, badges and avatars. A fill of your own that has to print takes `prints-fill`.
- In an `AppFrame` the page prints alone, over as many sheets as it fills. An open dialog or sheet prints in its place; menus, tooltips and toasts don't print. A long list prints all the rows it has loaded.
- Buttons and a table of contents print, as the library can't tell which of yours say something. Give what only works on a screen `print:hidden`. An app that hides its buttons on paper keeps those with `data-prints`: `FilterChip` marks what a list is filtered by.

## Testing

axe runs on every page that shows Kaeso's components, in light and dark, with zero violations allowed, and keyboard walks assert that focus moves and returns correctly. The general components are tested the same way in [Taso](https://taso-ui.com).
