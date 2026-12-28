import type { ComponentDocs } from "../../component-docs.js";

export const docs = {
  CapabilityIcons: {
    description:
      "What a model can do as small icons, each with its name as a tooltip: tool calling, reasoning, structured output, image and PDF input. After a model's name, or in a column of a list.",
    props: {
      aligned: "Keeps a place for every capability, in the same order in every row, so a column of them compares at a glance.",
      capabilities: "What the model can do.",
    },
  },
  ClientButton: {
    description:
      "Deprecated: the next minor release removes it. Use a round `Button` with `ClientLogo` as its `icon`: an agent client's logo, or its name where Kaeso doesn't show the logo.",
    props: {
      "aria-label": "What the button does for the client, such as Add to Claude; it holds the visible name.",
      client: "Which client it is; `cursor` is Grok Build, formerly Cursor.",
      name: "The client's name, shown in place of a logo Kaeso doesn't show.",
      onClick: "Opens how to connect the client.",
    },
  },
  ClientLogo: {
    description:
      "An agent client's own logo, such as Claude's, Grok Build's (formerly Cursor), GitHub Copilot's or ChatGPT's, for the `icon` of a round `Button`. The button's `aria-label` names the client, so the logo itself is silent; where `useHasClientLogo` says there is none, write the name instead.",
    props: {
      client: "Which client it is; `cursor` is Grok Build, formerly Cursor.",
    },
  },
  ConversationView: {
    description:
      "Deprecated: the next minor release removes it. A model conversation from a request log: role captions, prose, tool calls and results, reasoning, images, refusals. Inline images show; remote ones are links, so viewing a log never fetches them.",
    props: {
      density: "How much room each message gets.",
      footer: "Content after the last message, such as a composer.",
      markdown: "Draws text, reasoning and prose tool results as Markdown (safe: raw HTML stays text). The renderer loads the first time it is needed.",
      messages: "The conversation, message by message.",
    },
  },
  EffectiveAccess: {
    description:
      'What someone can do, at a glance: a row per group with the granted rights in words ("Every right", "None", or their names) and how many of the group\'s rights that is, under the roles it comes from; groups with nothing granted share one "No rights" row. A role chip with more to say has a dotted underline and says it in a tooltip. The detail, with a source per right, is RightsMatrix in read-only mode.',
    props: {
      action: "An action after the rows, such as a button that opens every right.",
      "aria-label": "The accessible name of the list.",
      groups: "The same groups as RightsMatrix; only `granted`, `label` and `code` are read.",
      sources: "What the access comes from, as chips above the rows: the member's roles.",
    },
  },
  GrantSummary: {
    description:
      "Used inside Kaeso; no component to choose. What an agent or a key may do, one short line each after a check mark, on a flat cut plate with 20px inside, the note under a hairline.",
    props: {
      action: "A small button after the note (or alone, at the end), such as Customize.",
      "aria-label": 'The list\'s accessible name ("What it can do").',
      footer: "A note under the lines in secondary text, such as how long it lasts.",
      items: "The lines, short and without a final period.",
      sections:
        "Collapsible sections in place of the lines, one per server: a title, a hint such as its count, the names as code once opened, and whether it starts open.",
    },
  },
  KeyDisplay: {
    description: "A redacted key: mono 13, a word badge for any state but active, a copy of the redacted form, and its access in an outline badge.",
    props: {
      access: '"Models", "Platform API", or both.',
      copy: "Hide the copy circle.",
      redacted: "The redacted key as the API returns it: sk-kso-AbC123…wxyz",
      state: "The key's state; disabled, expired and archived keys are shown dimmed.",
      stateBadge: "Shows the state's badge beside a key that isn't active (on by default); turn it off where a heading already names the state.",
    },
  },
  LimitMeter: {
    description:
      "A limit as a Meter: its kind, scope and window, hard or soft, how much is used and when it resets. Once it is reached it says so, and what happens to requests.",
    props: {
      alerts: "Alerts as ratios, such as [0.5, 0.8]: gaps in the track ahead of the bar.",
      hard: "Whether requests are refused at the limit (`true`) or only alerted (`false`).",
      kind: "What is limited: requests, tokens or spend, and over which period.",
      limit: "The limit.",
      resets: '"Resets in 12 days".',
      scope: '"Project", "Key ci-runner", "Member Ada". A text scope also names the meter for screen readers, and shows whole on hover when it doesn\'t fit.',
      used: "How much is used.",
      valueLabel: 'Formatted values: "$32.10 of $50.00".',
      window: '"Per minute", "Per month".',
    },
  },
  ModelLabel: {
    description:
      "A model: its maker's or provider's tile, its display name, then its id in mono. An id that only repeats the name (`gpt-5.4-mini` beside GPT-5.4 mini) is left out and shows on hover and focus. Never wider than its container: the id gives way first, ending in an ellipsis, and goes when fewer than a few of its characters would show (a short id shows whole or not at all); the name ends in an ellipsis last. What is cut off shows whole on hover and focus. On a phone the capability icons give way (the model's sheet lists them).",
    props: {
      capabilities:
        "What the model can do, shown as small marks after its name. In a list, `CapabilityIcons` with `aligned` in a column of its own compares better.",
      keepId: "Keeps the id even when it only repeats the name: in a list where people look up the id their app has to send.",
      mark: "Shows the provider's tile first (default); turn it off in a list grouped under each provider.",
      stacked: "With a name, puts the model id on its own line under it, so neither is cut short; for rows tall enough for two lines.",
      wrap: "Gives the name, or the id without one, a second line before it is cut and leaves the id beside it out; for a phone's narrow columns. With `stacked` the id stands under a name that needs only one of the two lines.",
      model: "The model id, in mono: after the name, quieter, or alone when there's no name.",
      name: "The display name, first.",
      provider: "The provider id, such as `openai` or `anthropic`.",
      providerName: "The provider's name from the gateway's provider list, which names its tile; the id without it.",
    },
  },
  ProviderBadge: {
    description:
      "A provider on a quiet tile, which says its name in a tooltip where it stands alone: its owner's own mark, which loads by need, or an icon of Kaeso's where it shows none. A mark its owner wants with more room around it, such as Docker's, is drawn only at the `page` size, whose tile grows to fit; every other size shows the provider icon. In a row about one model, the tile names the model's maker, read from the model id (a GPT model on Amazon Bedrock is an OpenAI model on Amazon Bedrock), and shows the maker's mark where Kaeso shows one. A `ProviderMarksProvider` around an app names the mark of providers whose id isn't one, such as custom providers that run vLLM or Ollama; where its `markOf` answers `null`, no company's logo is shown or loaded, a maker's, a client's and a source's included.",
    props: {
      decorative: "Hides the tile from assistive technology and leaves its tooltip out, where the text beside it already names the provider.",
      icon: "An icon for the tile when there is no mark, instead of the provider icon: for a choice that isn't one provider, such as any other server.",
      mark: "The mark to show instead of the provider id's own or the one `ProviderMarksProvider` names, such as `vllm`.",
      model:
        "The model the tile stands for, in a row about one model: its accessible name says the maker and the provider, and the tile shows the maker's mark where Kaeso shows one.",
      name: "The provider's name from the gateway's provider list: the badge's accessible name and the text `withName` writes; the id without it.",
      provider: "The provider id, such as `openai` or `anthropic`.",
      size: "The badge's size.",
      withName: "Writes the provider's name next to its tile.",
    },
  },
  ProviderPicker: {
    description:
      "Choosing a provider from any number of them, connected ones first with their key counts, then the rest from A to Z, each with its mark. Tiles for a dialog's first step, a pill for forms and toolbars, or a list that is always open. More than nine can be searched, by name, by id and by what else people call them, such as Claude for Anthropic.",
    props: {
      description: "One sentence of help under the control.",
      label: "The visible label.",
      layout: "The label above the control (`vertical`) or beside it (`horizontal`).",
      optional: "Adds “Optional” to the label, for forms where most fields are required.",
      required: "Marks it as required in a form.",
      allLabel:
        'Select only: a first option for no provider in particular, such as "All providers"; choosing it reports `null`, and so does the cross that stands in the arrow\'s place once a provider is chosen from more than nine.',
      appearance: "An always-open list for a dialog step, tiles with each provider's icon and name for a dialog's first step, or a pill that opens the list.",
      "aria-label":
        "What the picker is for, when there is no visible label: it names the list, and the pill, named by the provider it shows, reads it as its description.",
      autoFocus: "List and tiles: focuses the search field when it appears.",
      disabled: "Turns it off: it can't be used, and it looks dimmed.",
      disabledReason: "Why it is off: under the label, or as a tooltip where there is none.",
      fullWidth: "Select only: fills the container, and the list is as wide as the field.",
      loading: "Select only: the providers are on their way; a spinner after a moment.",
      readOnly: "Select only: shows the choice without an arrow, to be read and copied.",
      onValueChange: "Called with the chosen provider's id, or `null` for `allLabel`.",
      onChoose:
        "With `grid`: called when a tile is pressed, or taken with Enter, there or in the search, not when the arrow keys move the choice, so a dialog step can continue at once.",
      placeholder: "The search field's placeholder; in a pill without `allLabel`, also the text shown while nothing is chosen.",
      providers:
        "The providers: id, name, whether the organization has connected it, a short hint such as its key count, an icon for a choice without a mark, and `fallback` for one that fits when nothing else does, such as any other server: it stays last, whatever is searched.",
      ordered: "Keeps the providers in the order given instead of A to Z, for a list whose last entry, such as “Other”, must stay last.",
      size: "Select only: the height of the pill.",
      value: "The chosen provider's id, when you control it.",
    },
    deprecated: {
      error:
        "Errors are toasts, never text under a field: `error` marks the control invalid and stays its description for screen readers, but isn't drawn. Pass `invalid` and toast the message.",
    },
  },
  RequestTimeline: {
    description:
      "A bar of time to first byte against the total: 240px (default), 160px in a cell, or the width of its container (`full`) in an inspector. Under it each time sits over its label, so the line of times never wraps and a label that runs long in a language wraps under its own time: never cut, and the same height whatever the times are.",
    props: {
      totalMs: "The total time, in milliseconds.",
      ttfbMs: "The time to the first byte, in milliseconds.",
      width: "The width of the bar in pixels, or the full width.",
    },
  },
  RightsMatrix: {
    description:
      'Rights by group, for a role, a member or a key. Edit mode: a checkbox per right and per group (checked only when every right in it is granted, mixed when some are), requirements kept (granting "edit" grants "view"; withdrawing "view" withdraws "edit"), each right\'s needs said under it, and a right that can\'t change saying why under it. The matrix is one tab stop: the arrow keys move between checkboxes, and the right arrow reaches a right\'s sensitive mark. A group\'s name toggles the group, as a right\'s row toggles the right. Read-only mode: a mark per right and the roles that grant it. Rows keep their size whatever their state. Fits a sheet and a phone.',
    props: {
      "aria-label": "The accessible name of the matrix.",
      groups: "The rights, by category, with who holds each.",
      onChange: "The right the person toggled. With requirements, prefer `onRightsChange`, which has every change at once.",
      onRightsChange: "Every change one toggle makes, the toggled right first, then what it required or what required it.",
      originLabels: 'What the origin column says: `{ preset: "From Developer" }`. Defaults to "From role", "Added" and "Removed" in the provider\'s language.',
      readOnly: "No checkboxes: a mark per right and the roles that grant it.",
      searchable: "A search field above the groups that filters rights by name, code, description or group.",
    },
  },
  RolePicker: {
    description:
      "Choosing a role: built-in roles first, then custom ones under their own caption, each with its one-sentence description. A role the person can't give stays in the list, disabled, with the reason under it, so nobody wonders where it went.",
    props: {
      appearance: "A list with each role's description, or a compact select.",
      "aria-label": "The accessible name, for when there is no visible label.",
      disabled: "Turns it off: it can't be used, and it looks dimmed.",
      fullWidth: "Select only: fill the container.",
      label: "The select's visible label; a list is named by `aria-label` or the step around it.",
      name: "The field name the value is sent under in a form.",
      onValueChange: "Called with the chosen role's id.",
      roles: "The roles to choose from.",
      size: "The height of the control.",
      value: "The chosen role's id, when you control it.",
    },
  },
  ScopePicker: {
    description:
      "Deprecated: a ModelPicker with `multiple`, `wholeProviders` and `fullWidth` is the same field. Every request, or any mix of providers and models.",
    props: {
      description: "One sentence of help under the control.",
      error: "A message under the control that says what is wrong with the choice.",
      label: "The visible label.",
      layout: "The label above the control (`vertical`) or beside it (`horizontal`).",
      optional: "Adds “Optional” to the label, for forms where most fields are required.",
      required: "Marks it as required in a form.",
      "aria-label": "What the picker is for, when there is no visible label; it names the pill and the list.",
      defaultValue: "The providers and models chosen at first, when you don't control the value.",
      disabled: "Turns it off: the list doesn't open and the chips can't be removed.",
      everyLabel: 'The first option and the pill\'s text while nothing is chosen, such as "Every provider and model"; choosing it clears the choice.',
      models:
        "The models to offer: their value, provider, model id, name and whether they are deprecated. Deprecated models show once chosen, or behind the list's Show deprecated switch.",
      onValueChange: "Called with the chosen provider ids and model values. Choosing a provider drops its models, which it already covers.",
      providers:
        "The providers to offer: id, name, whether the organization has connected it, which lists it first, and whether it shows only once searched for.",
      size: "The height of the pill.",
      value: "The chosen provider ids and model values, when you control them.",
    },
  },
  SecretReveal: {
    description:
      "A secret that is shown once: the whole of it in a read-only field, the button that copies it, one line that says so, and what to paste where. Every way to copy it counts, with the button, by hand or with the code under it: the button then says Copied and steps back. The code shows the secret as Kaeso's lists do, with its middle left out, and copies all of it. Where the browser refuses to copy, the secret is selected and the line says so.",
    props: {
      apiKey: "Without effect: the snippets take `secret`.",
      baseUrl: "The gateway's address, for a `.env` tab and the SDK snippets under the secret. Without it, and without `snippets`, nothing stands there.",
      kind: "What the secret is, for the button and the field's name: a `key` (default), a signing `secret`, a `token` or a `link`.",
      model: "A model id for the code snippets.",
      name: "What the secret belongs to, for the field's name: “Key for checkout-web”.",
      onCopied: "Called each time the secret was copied: with the button, by hand, or inside a snippet that holds it.",
      secret: "The whole secret.",
      snippets: "What stands under the secret instead of the SDK snippets: others, such as a call of the Platform API, or none (`false`).",
    },
  },
  SourceBadge: {
    description:
      "A source's client, such as Claude Code, Codex or LiteLLM, on the same tile as a provider, with its owner's mark, or the source icon where Kaeso shows none. Its name stands beside it, or in a tooltip where it stands alone.",
    props: {
      kind: "The source's kind, such as `claude_code`, or a client app's id; one without a mark shows the source icon.",
      name: "The name beside the tile, or the tile's accessible name; the kind's product name by default.",
      size: "The tile's size, as a provider's tile.",
      withName: "Shows the name beside the tile.",
      decorative: "Hides the tile from assistive technology and leaves its tooltip out, where the text beside it already names the client.",
    },
  },
  StatusCode: {
    description:
      "An HTTP status: the code in mono, in its class color. Without `showText`, its phrase is in a tooltip that hover and keyboard focus open, with a focus ring.",
    props: {
      code: "The HTTP status code.",
      showText: "Writes the status's name next to its code.",
    },
  },
  UsageBreakdown: {
    description: "Deprecated: the next minor release removes it. `ShareBar` with `tokens` shows the same.",
    props: {
      tokens: "Tokens by kind, as in `ShareBar`.",
      loading: "Keeps the bar and the kinds of `tokens` in their places while the counts load.",
    },
  },
} satisfies ComponentDocs;
