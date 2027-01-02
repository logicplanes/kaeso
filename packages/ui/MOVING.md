# Moving to 0.12.0

What left the library with 0.12.0, and what to write in its place.

0.12.0 removes every name in the left column. TypeScript names each place in your app that still has one: update the package, run the type check, and look the name up here. Without an example, the name on the right takes what the one on the left took.

## Components

| Gone                                   | Instead                                                                                                                                                                                  |
| -------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Attachments`                          | `attachments` of `Composer` and `UserMessage`                                                                                                                                            |
| `Autocomplete`                         | `<Combobox freeText options={…} />`; an option is `{ value, label }`                                                                                                                     |
| `ButtonGroup`                          | `Segmented` for a choice of one, `Button`s side by side for actions                                                                                                                      |
| `ClientButton`                         | `<Button size="sm" icon={<ClientLogo client="claude" />} aria-label="Add to Claude" />`                                                                                                  |
| `ContextMenu`                          | `<Menu openOn="context">`, with one element in `Menu.Trigger`                                                                                                                            |
| `ConversationView`                     | `ResponseView` for a thread; `Markdown` and `JsonView` for a logged request ([example](#a-logged-request))                                                                               |
| `FilterRow`                            | `Toolbar`; `filtersLabel` is its `aria-label`                                                                                                                                            |
| `Flow`                                 | `<FlowCanvas readOnly background="plain" />` from `flow-canvas` ([example](#a-route))                                                                                                    |
| `FlowWorkspace`, `FlowWorkspace.Panel` | `inspector` of `FlowCanvas`, with a `FlowCanvas.Panel` in it; `panelLabel` is `inspectorLabel`, and `width` is gone                                                                      |
| `Heading`                              | `<Text as="h2" variant="title-sm">`                                                                                                                                                      |
| `LayerDialog`                          | `StepDialog` with `counted={false}` ([example](#a-list-first))                                                                                                                           |
| `ModelCard`                            | `ModelLabel` in a `List` or a `DataTable`; `Announcement` stays                                                                                                                          |
| `Pagination`                           | `hasMore` and `onLoadMore` of `DataTable` and `List`; there are no numbered pages                                                                                                        |
| `ScopePicker`                          | `<ModelPicker multiple wholeProviders fullWidth size="md" appearance="default" />`; `models` is `options`, `everyLabel` is `allLabel`                                                    |
| `Sidebar.Action`, `Sidebar.Header`     | `Sidebar.Search`, or a `Button` in `Sidebar.Footer`; `Sidebar.Brand` with `lead` is the head                                                                                             |
| `Sidebar.BackLink`                     | `<Sidebar.Item icon={icons.chevronLeft} href="/">Back to app</Sidebar.Item>`                                                                                                             |
| `Sidebar.Place`                        | `<Sidebar.Switcher side="bottom">` with the menu's rows; `Sidebar.Item` with `leading` for a place that is a link                                                                        |
| `Stat`, `StatGroup`                    | `Readout` in the `DashboardCell`s of a `Dashboard` ([example](#figures-side-by-side))                                                                                                    |
| `ThemeMenu`                            | `Segmented` with `useTheme` ([example](https://taso-ui.com/theming#choosing-a-theme))                                                                                                    |
| `TimeInput`                            | `<Input type="time" />`: its value is still `"14:45"`, but the browser writes it its own way, with AM and PM where that is usual; `utc` is `suffix="UTC"`, `onValueChange` is `onChange` |
| `UsageBreakdown`                       | `<ShareBar tokens={…} />`                                                                                                                                                                |
| `WindowTabs`, `WindowTab`              | an app's pages in its sidebar, a page's views in `Tabs`                                                                                                                                  |

## Props and values

| Gone                                                          | Instead                                                               |
| ------------------------------------------------------------- | --------------------------------------------------------------------- |
| `AppFrame band`, `bandStart`                                  | leave them out: the page's header is the window's title bar           |
| `AppFrame.Settings description`                               | begin with the content; `description` of the `Section` it is about    |
| `Badge tone="outline"`, `"ink"`                               | `neutral` for a word, `info` for what is new                          |
| `Button size="lg"`, `CopyButton size="lg"`                    | `md` in a form, `xl` on a page of its own                             |
| `Button variant="soft"`                                       | `ghost` with `pressed` for what is on, `secondary` for an action      |
| `Code shape`, `flow="box"`                                    | leave them out                                                        |
| `Dialog anchor`, `headerStart`                                | leave them out                                                        |
| `FlowCanvas background="dots"`                                | `side`, the default                                                   |
| `Kbd tone="onInk"`                                            | `inherit`                                                             |
| `Meter shape="gauge"`                                         | leave it out: the bar says the same                                   |
| `MetricTabs orientation`, `trend`, `trendColor`, `trendLabel` | `figures`                                                             |
| `PageHeader icon`                                             | leave it out: the page's entry in the sidebar shows it                |
| `Popover.Content padding="list"`                              | a `Menu` for a list of rows                                           |
| `ResponseMetrics size`                                        | leave it out                                                          |
| `Sheet side`                                                  | leave it out: a sheet comes from the right and fills a phone's screen |
| `Tag variant`                                                 | leave it out; `pressed` for what is on or off, a `Badge` for a word   |
| `Text variant="micro"`, `"metric"`                            | `caption`; a `Readout` for a figure                                   |
| `Toolbar overflow`                                            | leave it out: what doesn't fit moves to a second line                 |
| `Tooltip shape`                                               | leave it out                                                          |

## Helpers and constants

| Gone                                                          | Instead                                                                          |
| ------------------------------------------------------------- | -------------------------------------------------------------------------------- |
| `AGENT_MODELS`                                                | `agentModel(model)`                                                              |
| `CLIENT_MARKS`                                                | `<ClientLogo client="claude" />`                                                 |
| `DEFAULT_RANGE_PRESETS`                                       | `<DateRangePicker />` has them without `presets`                                 |
| `Badge` · `drawings`                                          | `ServiceAccount`                                                                 |
| `DialogLayer`                                                 | `DialogStep`                                                                     |
| `extendMarkdown`, `previewMarkdown`                           | `streaming` and `collapseAfter` of `Markdown`                                    |
| `FlowNode`                                                    | `FlowCanvasNode`, with `children` as a list of connections ([example](#a-route)) |
| `formatLatency`                                               | `useFormatters().formatDuration(ms, { precise: true })`                          |
| `groupSmall`                                                  | `Donut` groups small parts itself                                                |
| `icons.reveal`, `icons.switcher`                              | `icons.show`, `icons.unfold`                                                     |
| `initials`                                                    | `<Avatar name="Ada Okafor" />`                                                   |
| `KAESO_IDENTITY_VARIANTS`, `KAESO_IDENTITY_DEFAULT_VARIANTS`  | `KAESO_PROVIDER_BADGE_VARIANTS`, `KAESO_PROVIDER_BADGE_DEFAULT_VARIANTS`         |
| `keyLabel`                                                    | `<Kbd>mod</Kbd>`                                                                 |
| `MarkGlyph`, `PROVIDER_MARKS`, `VENDOR_MARK_KEYS`             | `<ProviderBadge provider="openai" />` or `useProviderTile`                       |
| `MODEL_MAKERS`                                                | `modelMaker("openai/gpt-6.2-sol")`                                               |
| `ProviderMark` · `parts`, `viewBox`, `wide`                   | `image` for a picture, or `d` and `color` on a grid of 24                        |
| `randomReleaseArt`, `RELEASE_ART_STYLES`                      | `nextReleaseArt(previous)`, `[...RELEASE_ART_FLAT_STYLES, "glow"]`               |
| `ShareBar` · `charts/donut`                                   | `ShareBar` from the package's root or `charts/share-bar`                         |
| `ScopePickerModel`, `ScopePickerProvider`, `ScopePickerValue` | `ModelPickerOption`, `ModelPickerProvider`, `ModelScope`                         |
| `shareLabel`, `wholeShares` · `charts/donut`                  | `wholeShares(values, formatters)` from the package's root                        |
| `SOURCE_MARKS`                                                | `<SourceBadge kind="codex" />`                                                   |
| `TagDot`                                                      | nothing: a tag has no dot                                                        |
| `waterfallGuides`, `waterfallStep`                            | `Waterfall` draws them itself                                                    |
| `withField`                                                   | `useFieldControl(props).wrap(control)`                                           |

## Tokens and styles

| Gone                                                                                        | Instead                                          |
| ------------------------------------------------------------------------------------------- | ------------------------------------------------ |
| `width.settingsWide`, `width.settingsSplit`, `section-beside`                               | `width.settings`; headings stand over their rows |
| `duration.screen`, `duration["close-screen"]`                                               | nothing: a phone's menu opens and closes at once |
| `providerMark` · Cartesia, Docker, OpenTelemetry, SiliconFlow, Standard Compute, Xinference | nothing: the marks are their owners' own files   |

## What looks different

| Component                         | Without a change of yours                                                         |
| --------------------------------- | --------------------------------------------------------------------------------- |
| `Code`                            | breaks in a line of text like the words beside it: `flow` is `text`, it was `box` |
| `DataTable density="comfortable"` | rows are 56px high, they were 48px                                                |
| `FlowCanvas`                      | stands on the ground `side`, without dots                                         |
| `Meter thresholds`                | only draw gaps in the bar; it turns amber at 80%, it did at the first threshold   |
| `SettingsRow`                     | a `Select` or another list in it is 240px wide                                    |
| `Sidebar`                         | rows are 30px high with a pointer                                                 |

## Examples

### Figures side by side

A `Readout` shows a figure with its change; its cells stand in one `Dashboard`.

```tsx
import { Dashboard, DashboardCell, Readout } from "@logicplanes/kaeso-ui";

export function Usage() {
  return (
    <Dashboard aria-label="Usage in the period">
      <DashboardCell title="Requests">
        <Readout value="12,480" change={{ value: 0.12 }} detail="vs. the previous 7 days" />
      </DashboardCell>
      <DashboardCell title="Errors">
        <Readout value="38" change={{ value: 0.3, better: "down" }} detail="0.3% of requests" />
      </DashboardCell>
    </Dashboard>
  );
}
```

### A list first

The first step is the list; what a row leads to is the second. Back stands at the foot.

```tsx
import { useState } from "react";
import { Input, List, StepDialog } from "@logicplanes/kaeso-ui";

const models = [
  { id: "gpt-6.2-sol", title: "gpt-6.2-sol" },
  { id: "claude-sonnet-5-6", title: "claude-sonnet-5-6" },
];

export function AddModel({ open, onOpenChange, onAdd }: { open: boolean; onOpenChange: (open: boolean) => void; onAdd: (model: string) => void }) {
  const [model, setModel] = useState("");
  const [step, setStep] = useState("list");
  const choose = (id: string) => {
    setModel(id);
    setStep("review");
  };
  const list = { id: "list", content: <List aria-label="Models" items={models} onOpen={(item) => choose(item.id)} /> };
  const review = { id: "review", title: `Review ${model}`, content: <Input label="Display name" defaultValue={model} /> };
  return (
    <StepDialog
      open={open}
      onOpenChange={onOpenChange}
      title="Add model"
      counted={false}
      steps={model ? [list, review] : [list]}
      step={step}
      onStepChange={setStep}
      submitLabel={step === "review" ? "Add model" : undefined}
      onSubmit={() => onAdd(model)}
    />
  );
}
```

### A route

A route is a tree: every connection leads to one step.

```tsx
import { FlowCanvas, type FlowCanvasNode } from "@logicplanes/kaeso-ui/flow-canvas";

const fallback: FlowCanvasNode = { id: "claude", kind: "Model", title: "claude-sonnet-5-6" };
const model: FlowCanvasNode = { id: "gpt", kind: "Model", title: "gpt-6.2-sol", children: [{ id: "gpt-claude", variant: "fallback", node: fallback }] };
const route: FlowCanvasNode = { id: "app", kind: "Alias", title: "support", children: [{ id: "app-gpt", node: model }] };

export function Route() {
  return <FlowCanvas readOnly background="plain" aria-label="Route of support" root={route} />;
}
```

### A logged request

The types `ConversationMessage` and `ContentBlock` stay in the package's root.

```tsx
import { JsonView, type ContentBlock, type ConversationMessage } from "@logicplanes/kaeso-ui";
import { Markdown } from "@logicplanes/kaeso-ui/markdown";

export function LoggedMessage({ message }: { message: ConversationMessage }) {
  const blocks: ContentBlock[] = typeof message.content === "string" ? [{ type: "text", text: message.content }] : message.content;
  return blocks.map((block, i) => {
    if (block.type === "text") return <Markdown key={i} text={block.text} />;
    if (block.type === "tool_call") return <JsonView key={i} value={block.arguments} />;
    return null;
  });
}
```
