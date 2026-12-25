# Motion

Quick, decelerating, from the trigger, never bouncing and never in the way. Motion explains where something came from or that something changed; it never decorates. Durations and curves: `../ai/tokens.md`.

## When to animate

- **How often decides.** Something people do many times a day, or from the keyboard, happens at once: the command palette, shortcuts such as `[` for the sidebar, Escape, Enter on a focused trigger. A popup opened or closed from the keyboard appears and goes without motion (Base UI's `data-instant`, and dialogs and sheets while the last input was a key).
- **Every animation has a job:** feedback that a press landed, where a popup or sheet came from, that a value or a state changed. Nothing moves for its own sake.
- **Only `transform` and `opacity`.** Width, height, margins and positions change at once; whatever has to travel is drawn in place with a transform. A sidebar that collapses changes the page's layout once and slides the sidebar and the page on the compositor; `AppFrame`'s page follows by itself, and a page beside a `Sidebar` in a layout of your own marks its column with `data-sidebar-follows`.
- **Interruptible.** Anything that can reverse halfway uses transitions or the Web Animations API, starting from where it is, never a keyframe that restarts.

## Durations

| Token                                                | Use                                                                   |
| ---------------------------------------------------- | --------------------------------------------------------------------- |
| `--k-duration-fast`                                  | Hover and color changes                                               |
| `--k-duration-press`                                 | A button scaling down while pressed                                   |
| `--k-duration-swap`                                  | An icon that changes with state cross-fading                          |
| `--k-duration-overlay`, `--k-duration-close-overlay` | Menus, popovers and tooltips opening, closing                         |
| `--k-duration-dialog`, `--k-duration-close-dialog`   | Dialogs opening, closing                                              |
| `--k-duration-sheet`, `--k-duration-close-sheet`     | Sheets opening, closing; the sidebar sliding in and out               |
| `--k-duration-screen`, `--k-duration-close-screen`   | A phone's navigation arriving over the whole screen, leaving          |
| `--k-duration-toast-in`, `--k-duration-toast-out`    | A toast arriving, leaving                                             |
| `--k-duration-indicator`                             | Tab and segment indicators, the switch thumb                          |
| `--k-duration-disclosure`                            | A collapsible's content fading in                                     |
| `--k-duration-chart`                                 | Chart values changing                                                 |
| `--k-duration-roll`                                  | A number's digits rolling to a new value                              |
| `--k-duration-check`, `--k-duration-radio`           | The checkmark drawing in, the radio dot                               |
| `--k-duration-copied`                                | How long "Copied" stays (not a motion)                                |
| `--k-duration-fresh`                                 | How long a new table row keeps its highlight while its fill fades out |

Every motion stays under 300ms: presses 120ms, tooltips and menus 180ms, dialogs 200ms, sheets 260ms. Leaving takes less time than arriving.

## Easing

| Token               | Curve                             | Use                                                                                    |
| ------------------- | --------------------------------- | -------------------------------------------------------------------------------------- |
| `--k-ease-standard` | `cubic-bezier(0.23, 1, 0.32, 1)`  | Anything that appears, changes color or responds to a press                            |
| `--k-ease-overlay`  | `cubic-bezier(0.16, 1, 0.3, 1)`   | Popups and dialogs arriving                                                            |
| `--k-ease-exit`     | `cubic-bezier(0.23, 1, 0.32, 1)`  | Anything leaving: it eases out too, never in                                           |
| `--k-ease-move`     | `cubic-bezier(0.77, 0, 0.175, 1)` | Something already on screen that moves or changes shape: indicators, a dialog resizing |
| `--k-ease-drawer`   | `cubic-bezier(0.32, 0.72, 0, 1)`  | Sheets and the sidebar sliding from their edge                                         |
| `--k-ease-pulse`    | `cubic-bezier(0.4, 0, 0.6, 1)`    | Loading only                                                                           |

Never ease in: an element that starts slowly feels late. The CSS keywords (`ease`, `ease-in-out`) are too weak to use.

## Loading

Loading keeps one beat of 600ms on the pulse easing. The spinner is three routes on a ring, like the three branches of the mark; it advances a third of a turn per beat. The skeleton breathes over 1.6 seconds.

- A busy control says so at once (`aria-busy`, clicks ignored); its spinner waits out the 300ms delay, then stays at least 400ms so it never flickers. `useDelayedLoading` times any other indicator the same way.
- A page's own indicator that goes away with the page can wait out the delay in CSS alone: `show-after-delay`.
- A skeleton is the shape of the page, not an indicator: it takes its place at once but stays unseen for 150ms (`--k-skeleton-delay`), so a load faster than that shows nothing and nothing moves when it lands.
- With reduced motion the ring holds still and the light passes from route to route by opacity alone; skeletons hold still.

## Rules

- A pressed button scales to 0.97 and back, and never when it is disabled; `static` keeps one still where the movement would distract. With reduced motion it only darkens.
- Popups (menus, popovers, selects, tooltips) grow from 0.95 at their trigger (`transform-origin` from Base UI's `--transform-origin`) as they fade in, and shrink back as they fade out. Dialogs grow from 0.95 in the center. Sheets slide from their edge. Nothing grows from 0.
- The first tooltip waits 500ms; the next one opens at once and without motion while one has just been shown.
- A dialog whose content changes stays centered and grows or shrinks to its new size from the size it has, in `--k-duration-dialog` on the `move` curve; a sheet from the bottom grows upwards. A dialog's content takes its new size and place at once and only the dialog's edges move over it, so a button never slides away from a pointer pressing it. Keep one dialog open through a task, and change its content, rather than closing one dialog and opening another. Its layers and steps cross-fade in place through a 2px blur.
- A collapsible takes its height at once and fades its content in; it closes at once.
- Hover effects only exist where a fine pointer can hover (`@media (hover: hover) and (pointer: fine)`), so a tap never leaves one behind.
- A state outranks hover. An open, pressed, selected, checked or invalid control keeps its look under the pointer, so it never turns back to the hover of its resting state and switches again when the pointer leaves. A state that answers the pointer says so itself (`selected:hover:bg-fill-3`). The `hover:` variant and every hover rule in the styles add no specificity (`:where(:hover)`).
- A tooltip never changes the look of the control it names.
- Toasts pause their timers while the pointer is over them, while the window is in the background and while the tab is hidden.
- No page-enter animation and no loops but loading's.
- Never `transition: all`; only the properties that change.
- With reduced motion, transforms are removed and only opacity changes remain.
- Input is never blocked by an animation: a closing menu does not delay the next click.
