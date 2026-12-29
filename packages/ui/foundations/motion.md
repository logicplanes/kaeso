# Motion

Quick, decelerating, from the trigger, never bouncing and never in the way. Motion explains where something came from or that something changed; it never decorates. Durations and curves: `../ai/tokens.md`.

## When to animate

- **How often decides.** Something people do many times a day, or from the keyboard, happens at once: the command palette, shortcuts such as `[` for the sidebar, Escape, Enter on a focused trigger. So does the menu that fills a phone's screen: it is there and gone in one frame, another area's pages change in one, and the page behind it holds still. A popup opened or closed from the keyboard appears and goes without motion (Base UI's `data-instant`, and dialogs and sheets while the last input was a key). The command palette also keeps one height while its results change, so nothing moves between two letters.
- **Every animation has a job:** feedback that a press landed, where a popup or sheet came from, that a value or a state changed. Nothing moves for its own sake.
- **Only `transform` and `opacity`**, and the height of a collapsible. Width, height, margins and positions change at once; whatever has to travel is drawn in place with a transform. A sidebar that collapses changes the page's layout once and slides the sidebar and the page on the compositor; `AppFrame`'s page follows by itself, and a page beside a `Sidebar` in a layout of your own marks its column with `data-sidebar-follows`.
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
| `--k-duration-toast-in`, `--k-duration-toast-out`    | A toast arriving, leaving                                             |
| `--k-duration-indicator`                             | Tab and segment indicators, the switch thumb; from the keyboard 0     |
| `--k-duration-disclosure`                            | A collapsible opening; it closes in four fifths of it                 |
| `--k-duration-chart`                                 | Chart values changing                                                 |
| `--k-duration-roll`                                  | A number's digits rolling to a new value                              |
| `--k-duration-check`, `--k-duration-radio`           | The checkmark drawing in, the radio dot                               |
| `--k-duration-copied`                                | How long "Copied" stays (not a motion)                                |
| `--k-duration-fresh`                                 | How long a new table row keeps its highlight while its fill fades out |

Every motion stays under 300ms: presses 120ms, tooltips and menus 180ms, dialogs 200ms, sheets 260ms. Leaving takes less time than arriving.

## Easing

| Token               | Curve                             | Use                                                                         |
| ------------------- | --------------------------------- | --------------------------------------------------------------------------- |
| `--k-ease-standard` | `cubic-bezier(0.23, 1, 0.32, 1)`  | Anything that appears, changes color or responds to a press                 |
| `--k-ease-overlay`  | `cubic-bezier(0.16, 1, 0.3, 1)`   | Popups and dialogs arriving                                                 |
| `--k-ease-exit`     | `cubic-bezier(0.23, 1, 0.32, 1)`  | Anything leaving: it eases out too, never in                                |
| `--k-ease-move`     | `cubic-bezier(0.77, 0, 0.175, 1)` | Something already on screen that moves or changes shape: indicators, charts |
| `--k-ease-drawer`   | `cubic-bezier(0.32, 0.72, 0, 1)`  | Sheets and the sidebar sliding from their edge, a dialog taking a new size  |
| `--k-ease-pulse`    | `cubic-bezier(0.4, 0, 0.6, 1)`    | Loading only                                                                |

Never ease in: an element that starts slowly feels late. The CSS keywords (`ease`, `ease-in-out`) are too weak to use.

## Loading

Loading keeps one beat of 600ms on the pulse easing. The spinner is three routes on a ring, like the three branches of the mark; it advances a third of a turn per beat. The skeleton breathes over 1.6 seconds.

- A busy control says so at once (`aria-busy`, clicks ignored); its spinner waits out the 300ms delay, then stays at least 400ms so it never flickers. `useDelayedLoading` times any other indicator the same way.
- On its own it is a `Loader`: with its words beside it, or alone in a page or an area whose shape nobody knows yet, one size larger. It comes in `--k-duration-sheet`, so work that ends right after the delay doesn't flash, and it is heard; a `Spinner` is silent and only ever a part of a control. Anything else that goes away with its page can wait and come the same way in CSS alone: `show-after-delay`.
- A skeleton is the shape of the page, not an indicator: it takes its place at once but stays unseen for 150ms (`--k-skeleton-delay`), so a load faster than that shows nothing and nothing moves when it lands. Then it comes in `--k-duration-sheet`, so one that ends right after doesn't flash. A skeleton that takes over from another, a sheet's content from the sheet or a page's parts from the page, goes on in the same breath instead of hiding again; `Skeleton` sees to that by itself.
- Its bars are a share of the color of the words they stand for, more for a line than for a plate, so a title leads its sentence before either is there. Set the text's tone on the parent, never a fill on the skeleton.
- With reduced motion the ring holds still and the light passes from route to route by opacity alone; skeletons hold still.

## Rules

- A pressed button scales to 0.96 and back, and never when it is disabled; `static` keeps one still where the movement would distract. With reduced motion it only darkens.
- A layer moves by the same few pixels whatever its size; one that only scaled would jump more the bigger it is. Popups (menus, popovers, selects, tooltips) come 4px from their trigger and from 0.98 at it (`transform-origin` from Base UI's `--transform-origin`); dialogs rise 6px from 0.985; sheets slide from their edge. Each says in `--k-away` where it is while it isn't there, and the class `away` plays the way in and out, also for a dialog that is mounted already open. One its owner removes while it is open leaves as a copy nothing can reach (`utils/last-look.ts`).
- A surface is opaque before it has arrived (`--k-duration-fast` for the opacity), so the page's text never shows through its own for long.
- The first tooltip waits 500ms, unless what it explains is pressed and does nothing else; the next one opens at once and without motion while one has just been shown.
- Every dialog is in the middle of the window, the whole window and not the page beside a sidebar, for as long as it is open: when it opens, while its content loads, after somebody has pressed or typed in it, in every step and in a window of another size. A dialog whose content changes takes its new height and with it its new place in one movement from the size it has, head and foot evenly apart, in `--k-duration-dialog` on the `drawer` curve, which moves in its first frame; a change on the way goes on from where it is, and its foot rides on the edge. 24px from the window's edges its body scrolls. A phone's sheet stands at the foot of the screen and grows upwards. Searching in its list never makes it lower, until another page: a new step or layer, or a dialog with another title. What a pointer presses in it stands still until the press is over, also when something arrives meanwhile, so a button never slides away from under it. While a list, a menu or a calendar is open from one of its fields, it takes its new size at once and they go with the field. Keep one dialog open through a task, and change its content, rather than closing one dialog and opening another. A new layer or step is there in the first frame, never beside the old one or after an empty one, and settles by 8px from the side it lies on.
- A collapsible opens in height and light together, and what stands under it moves along; it closes a little faster. In a dialog the dialog grows with it. From the keyboard and with reduced motion it is open or closed at once.
- Hover effects only exist where a fine pointer can hover (`@media (hover: hover) and (pointer: fine)`), so a tap never leaves one behind.
- A state outranks hover. An open, pressed, selected, checked or invalid control keeps its look under the pointer, so it never turns back to the hover of its resting state and switches again when the pointer leaves. A state that answers the pointer says so itself (`selected:hover:bg-fill-3`). The `hover:` variant and every hover rule in the styles add no specificity (`:where(:hover)`).
- A tooltip never changes the look of the control it names.
- Toasts pause their timers while the pointer is over them, while the window is in the background and while the tab is hidden.
- No page-enter animation and no loops but loading's.
- Never `transition: all`; only the properties that change.
- With reduced motion, transforms are removed and only opacity changes remain.
- Input is never blocked by an animation: a closing menu does not delay the next click.
