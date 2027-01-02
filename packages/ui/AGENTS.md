# Kaeso UI for agents

How an agent builds Kaeso screens with `@logicplanes/kaeso-ui`. Read this before writing interface code. It ships in the package (`node_modules/@logicplanes/kaeso-ui/AGENTS.md`).

The general components, such as a button, a field, a menu or a chart, come from [Taso](https://taso-ui.com), Logicplanes' UI library, and are imported from here under the same names. What knows Kaeso, such as its frame, its lists and its rights, is this package's own. Building something that isn't a Kaeso interface? Take `@logicplanes/taso` instead.

## Load it in your project

So your agent reads these rules every time it works on the interface:

- **Claude Code:** add this line to your project's `CLAUDE.md`:

  ```
  @node_modules/@logicplanes/kaeso-ui/AGENTS.md
  ```

- **Codex, Grok Build (formerly Cursor) and other agents that read `AGENTS.md`:** add this line to your project's `AGENTS.md`:

  ```
  Before writing interface code, read node_modules/@logicplanes/kaeso-ui/AGENTS.md and follow it.
  ```

## Foundations

The design system behind the components, in `node_modules/@logicplanes/kaeso-ui/foundations/`. Read the one that matches what you are doing:

| File                           | Read it when                                      |
| ------------------------------ | ------------------------------------------------- |
| `foundations/tokens.md`        | Writing any class: only token values exist        |
| `foundations/color.md`         | Choosing a surface, a text role or a status color |
| `foundations/typography.md`    | Setting text, numbers, ids or code                |
| `foundations/shape.md`         | Choosing a radius, nesting surfaces               |
| `foundations/elevation.md`     | Drawing a line, a ring or a raised surface        |
| `foundations/layout.md`        | Placing anything on a page: one gutter, one edge  |
| `foundations/motion.md`        | Animating anything, showing loading               |
| `foundations/icons.md`         | Placing an icon                                   |
| `foundations/writing.md`       | Writing any label, message, empty state or error  |
| `foundations/accessibility.md` | Building anything interactive                     |
| `foundations/psychology.md`    | Reviewing a screen: the 27 perception rules       |

## Machine-readable

- `node_modules/@logicplanes/kaeso-ui/ai/component-registry.md`: every component, its import, props, types, defaults and variants, generated from the types. The same as JSON in `ai/component-registry.json`.
- `node_modules/@logicplanes/kaeso-ui/ai/component-guides.md`: for every component of Kaeso's own, what it is for, keyboard, accessibility, do and don't, and every example's code. Read a component's section before using it for the first time.
- `node_modules/@logicplanes/kaeso-ui/ai/tokens.md`: every token value, light and dark. `ai/icons.md`: the icon vocabulary.
- [taso-ui.com/llms.txt](https://taso-ui.com/llms.txt): the same guide for every general component, in plain text. Each component's page there has **Copy page**, which copies it as Markdown.

## Setup

With Tailwind CSS v4, in the app's stylesheet:

```css
@import "tailwindcss";
@import "@logicplanes/kaeso-ui/tailwind.css";
```

Without Tailwind, import `@logicplanes/kaeso-ui/styles.css` once. Then wrap the app once:

```tsx
import { ThemeProvider, TooltipProvider, Toaster } from "@logicplanes/kaeso-ui";

export function Providers({ children }: { children: React.ReactNode }) {
  return (
    <ThemeProvider>
      <TooltipProvider>
        {children}
        <Toaster />
      </TooltipProvider>
    </ThemeProvider>
  );
}
```

A phone is defined once, in Taso (a finger, and narrower than 640px or lower than 480px), with the variants `phone` and `foot`; what needs a phone never goes by `max-sm:`, which a small desktop window is too. On a phone menus, selects and popovers come from the foot of the screen; `<ThemeProvider sheetsOnPhone={false}>` keeps them beside their button.

## The rules

1. **Compose, never design.** The console is built only from `@logicplanes/kaeso-ui`. If something is missing, it is added to the library, or to Taso when every app could use it, not drawn in the app.
2. **`className` is for layout only**: margin, width, grid placement, flex. Never color, radius, shadow, font or padding on a component; use its props and variants.
3. **Only token values exist.** `bg-panel`, `text-fg-secondary`, `h-36`, `rounded-pill`. There is no `bg-blue-500`, no `p-7`, no arbitrary values, no `dark:`.
4. **Wrap inputs in `Field`** (or give them `label`) for the label, hint and error. A bare input without a label or an `aria-label` is a bug.
5. **One primary button per view.** Everything else is secondary or ghost.
6. **No decorative cards and no decorative icons.** Content sits on the panel; empty states and dialogs carry words. An empty page or sheet may show its place's own icon above them, small (`Empty icon`), never another, also where a list would be (`List` with `empty`); under a table's head (`DataTable` with `empty`) there is none, and a section or a card says it in one quiet line (`Empty size="compact"`).
7. **Color only for data and status**, and a status always has a word.
8. **Use the formatters** for money, tokens, durations and dates: `useFormatters()` in components, so they follow the nearest `LocaleProvider` on the server too; `@logicplanes/kaeso-ui/format` outside React. Money stays an exact decimal string.
9. **Use the icon vocabulary**: `icons.key`, `icons.model`, never an icon picked by look.
10. **Copy follows the voice**: sentence case, a verb first on buttons, no exclamation points or emoji, errors that say what to do next.
11. **Leave room.** Let the panel breathe: the components bring their own spacing, so don't pack screens with extra wrappers, borders or headings. Fewer elements, each one clear.
12. **One edge per page.** Every box, from a button to a row's hover fill, starts on the gutter (24px, 16px on phones), and the text inside a box 12px further in; on a phone rows run from edge to edge and their text stands on the gutter itself (`foundations/layout.md`). Lists, tables, logs and dashboards keep that gutter on the panel; a settings page or a form (`AppFrame.Settings`) keeps it on a 760px column centred beside the sidebar, with its title. Never pull a component into the gutter with a negative margin.

## Which component for which job

| Job                                      | Use                                                                                                                                                                                      |
| ---------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| App layout                               | `AppFrame` with `Sidebar`, `PageHeader`, `AppFrame.Body`                                                                                                                                 |
| An app with several areas                | `AppSidebar`: a rail of the areas and a panel of their pages; on a phone a `PhoneNav`                                                                                                    |
| Settings page or form                    | `AppFrame.Settings` (a column centred beside the sidebar; begin with the content, and say what someone needs to know beside the section it belongs with), `SettingsGroup`, `SettingsRow` |
| A collection people scan and act on      | `List` with group headers; things that belong to one place each: groups with a mark (`leading`), its `state`, a figure (`date`) and one control (`end`)                                  |
| A collection people compare by column    | `DataTable` (virtualized, sortable)                                                                                                                                                      |
| A few things side by side, only to read  | `Table` with an `aria-label`, its figures at `align="end"`                                                                                                                               |
| Filters above a collection               | `Toolbar` with `Toolbar.Search` and `Select`s; filters people add are `FilterChip`s in its `filters`; its sort and `DisplayOptions` as `end`, what adds to the list as `action`          |
| A choice among 2–4 views                 | `Segmented`; page views and the parts of one thing: `Tabs variant="pill"`                                                                                                                |
| One of many options                      | `Select`; searchable: `Combobox`                                                                                                                                                         |
| Which role somebody gets                 | `RolePicker`: in a form `appearance="select"` with `withDescription`, where the role is the question the list; “Every role” or “none” is `apart`                                         |
| What can be done with one thing          | `Menu` behind three dots, what can't be undone last with `variant="danger"`; more than ten entries: `SearchMenu`                                                                         |
| A few settings, or a small form          | `Popover` beside its button, with a `title`; its buttons go into `footer`, and a form sets `trapFocus`                                                                                   |
| A confirmation of an irreversible action | `AlertDialog`; deletion: `tone="danger"`, and `confirmText` for a resource that holds a lot; leaving without saving: `tone="leave"`                                                      |
| A short form over the page               | `Dialog` with `submitLabel`, `onSubmit` and `blockedReason`: it draws Cancel and the button and says what is missing. One that is only read has no buttons                               |
| A task in several steps                  | `StepDialog`: one question per step; without `counted`, a list and then what was chosen from it                                                                                          |
| A dialog that opens fresh every time     | `DialogScope` around the component that keeps its state                                                                                                                                  |
| Feedback after an action                 | `toast()`, with Undo for reversible actions                                                                                                                                              |
| A secret shown once                      | `SecretReveal`                                                                                                                                                                           |
| A word, a sentence, a figure             | `Text`: `body` for names and values, `small` with `tone="secondary"` for the line under them, `truncate` for one line; a heading is `as="h2"` with a title size                          |
| A word that sets one thing apart         | `Badge`, with `hint` for the reason; the state every row has: `Status`, `neutral` when it is as it should be; a count or a version: `Text variant="small"`, never a badge                |
| Whose something is, or who did it        | `Avatar`: people round, the rest square; `decorative` beside the name; a project with its `color`; `kind="service"` for what acts by itself                                              |
| A thing to press, switch or take away    | `Tag`: a ring where it answers a press (`onClick`, `pressed`, `onRemove`), a fill where it only stands there; `hint` for the reason                                                      |
| What a tool, a call or a template takes  | `ParameterList`: name, type in words, required or its default, what it means                                                                                                             |
| Which model, provider or client app      | `ModelLabel`, `ProviderBadge`, `SourceBadge`: `decorative` beside the name; an id that only repeats a model's name is left out, `keepId` where people look ids up                        |
| A name or a command in a sentence        | `Code`; a message with `backticks`: `CodeText`. A value alone, in a list or a table: `Text mono`; to copy: `CopyButton`, `CodeBlock`                                                     |
| Words that lead somewhere                | `Link`: in a sentence as it is, on a line of its own `action`, a name in a list or a table `standalone`, in a foot `quiet`; an action in a sentence: `Button variant="link"`             |
| A key to press                           | `shortcut` of the button, menu item or tooltip it belongs to; elsewhere `Kbd` with `keys`, and `tone="plain"`, letters without a cap, in rows of a menu or a search                      |
| Numbers at a glance                      | `Dashboard` with `DashboardCell` and `Readout`; several over their chart: `MetricTabs figures`                                                                                           |
| Content still loading                    | `Skeleton` in the shape of what comes, its `text` where the words are known; `List`, `DataTable` and the charts draw their own with `loading`                                            |
| Something under way, its result unknown  | `Loader` with a `label`; alone in a page or an area `size="lg"` with `hideLabel`. A button, a field and a banner show it by themselves with `loading`                                    |
| Nothing to show yet                      | `Empty` with one action; as `List`/`DataTable` `empty` where the list would be; in a section or a card one line, `size="compact"`, the action on the heading's line                      |

## A screen

```tsx
import { AppFrame, Sidebar, PageHeader, Toolbar, FilterChip, DataTable, Button, icons } from "@logicplanes/kaeso-ui";

export function RequestLogs({ rows }: { rows: LogRow[] }) {
  return (
    <AppFrame brandHref="/" sidebar={<ConsoleSidebar current="logs" />}>
      <PageHeader start={<AppFrame.MenuButton />} title="Request logs" actions={<Button variant="secondary">Export CSV</Button>} />
      <Toolbar>
        <Toolbar.Search aria-label="Search logs" placeholder="Search logs" />
        <FilterChip property="Status" operator="is" value="2xx" />
      </Toolbar>
      <AppFrame.Body>
        <DataTable data={rows} columns={columns} />
      </AppFrame.Body>
    </AppFrame>
  );
}
```
