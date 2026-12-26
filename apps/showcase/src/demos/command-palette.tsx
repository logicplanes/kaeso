import { useState } from "react";
import { Button, CommandPalette, CommandPalettePending, icons, type CommandGroup, type CommandItem } from "@logicplanes/kaeso-ui";
import { keys, members, models, projects, providerNames } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

const here = projects[0]!.name;

const pages: CommandItem[] = [
  { id: "overview", label: "Overview", icon: icons.overview, hint: here, shortcut: [["g"], ["o"]] },
  { id: "analytics", label: "Analytics", icon: icons.usage, hint: here, shortcut: [["g"], ["u"]], keywords: ["usage", "cost", "spend"] },
  { id: "logs", label: "Request logs", icon: icons.requestLog, hint: here, shortcut: [["g"], ["l"]], keywords: ["history", "calls"] },
  { id: "keys", label: "API keys", icon: icons.key, hint: here, shortcut: [["g"], ["k"]], keywords: ["tokens", "secrets"] },
  { id: "models", label: "Models", icon: icons.model, hint: here, shortcut: [["g"], ["m"]] },
  { id: "limits", label: "Limits", icon: icons.limit, hint: here, shortcut: [["g"], ["i"]], keywords: ["budgets", "quota"] },
  { id: "members", label: "Members", icon: icons.members, hint: here, shortcut: [["g"], ["e"]], keywords: ["users", "people", "team"] },
  { id: "org-members", label: "Members", icon: icons.members, hint: "Organization settings", keywords: ["users", "people", "team"] },
  { id: "org-limits", label: "Limits", icon: icons.limit, hint: "Organization settings", keywords: ["budgets", "quota"] },
  { id: "logging", label: "Logging", icon: icons.requestLog, hint: "Organization settings", keywords: ["retention"] },
  { id: "audit-log", label: "Audit log", icon: icons.audit, hint: "Organization settings", keywords: ["history", "changes"] },
  { id: "appearance", label: "Appearance", icon: icons.themeSystem, hint: "Account", keywords: ["theme", "dark mode"] },
];

const groups: CommandGroup[] = [
  {
    label: "Recent",
    items: [
      { id: "recent-key", label: keys[0]!.name, icon: icons.key, hint: "Key" },
      { id: "recent-model", label: "Claude Sonnet 4.5", icon: icons.model, hint: "Model" },
      { id: "recent-project", label: projects[1]!.name, icon: icons.project, hint: "Project" },
    ],
  },
  {
    label: "Create",
    items: [
      { id: "new-key", label: "Create key", icon: icons.add, shortcut: ["c"], action: "Create" },
      { id: "new-limit", label: "Add limit", icon: icons.add, action: "Add" },
      { id: "new-member", label: "Invite member", icon: icons.add, action: "Invite" },
    ],
  },
  {
    label: "Go to",
    items: [
      { id: "pages", label: "All pages", icon: icons.overview, children: [{ label: "Pages", items: pages }] },
      {
        id: "switch",
        label: "Switch project",
        icon: icons.project,
        children: [{ label: "Projects", items: projects.map((p) => ({ id: p.id, label: p.name, icon: icons.project, action: "Switch" })) }],
      },
      {
        id: "catalogue",
        label: "Find a model",
        icon: icons.model,
        children: [
          { label: "Models", items: models.map((m) => ({ id: m.id, label: m.name, hint: providerNames[m.provider], keywords: [m.model], icon: icons.model })) },
        ],
      },
      {
        id: "people",
        label: "Find a person",
        icon: icons.member,
        children: [{ label: "People", items: members.map((m) => ({ id: m.id, label: m.name, hint: m.email, icon: icons.member })) }],
      },
      {
        id: "theme",
        label: "Theme",
        icon: icons.themeDark,
        children: [
          {
            items: [
              { id: "theme-light", label: "Use the light theme", icon: icons.themeLight, action: "Use" },
              { id: "theme-dark", label: "Use the dark theme", icon: icons.themeDark, action: "Use" },
            ],
          },
        ],
      },
    ],
  },
];

export const meta = {
  title: "CommandPalette",
  description: "One place to find a page, a person or a model and to do something about it, without leaving the keyboard.",
  group: "Components",
  entry: "command-palette",
  import: "CommandPalette",
  pending: "CommandPalettePending",
  keyboard: [
    ["mod K", "Opens"],
    ["Up Down", "Moves"],
    ["Enter", "Opens the item or its page"],
    ["Backspace", "Goes back a page when the search is empty"],
    ["Escape", "Closes; on a nested page, clears the search, then goes back a page"],
  ],
  a11y: [
    "The input is a combobox controlling the results listbox; the active result is announced.",
    "A result is named by its label, with its hint and shortcut after a pause.",
    "On a nested page, the button before the search goes back a page.",
    "After typing pauses, a screen reader hears how many results match.",
  ],
};
export const examples = [
  {
    id: "basic",
    title: "Basic",
    fn: "Basic",
    description: "Where its code loads on demand, `CommandPalettePending` holds its place with what is typed meanwhile.",
  },
];
export function Basic() {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const elsewhere = [{ id: "docs", label: `Search the documentation for “${query}”`, icon: icons.externalLink }];
  return (
    <>
      <Button leadingIcon={icons.search} onClick={() => setOpen(true)} size="lg">
        Search
      </Button>
      <CommandPalette
        open={open}
        onOpenChange={(next) => {
          setQuery("");
          setOpen(next);
        }}
        query={query}
        onQueryChange={setQuery}
        groups={groups}
        elsewhere={elsewhere}
        placeholder="Search pages, people and models"
        hotkey={false}
      />
    </>
  );
}
export function States() {
  return (
    <>
      <StateSection title="Before typing">
        <CommandPalette inline groups={groups} />
      </StateSection>
      <StateSection title="Found, mistyped, and nothing found">
        <div className="flex flex-col gap-24">
          <CommandPalette inline groups={groups} defaultQuery="log" />
          <CommandPalette inline groups={groups} defaultQuery="reqest logs" />
          <CommandPalette
            inline
            groups={groups}
            defaultQuery="zzz"
            elsewhere={[{ id: "docs", label: "Search the documentation for “zzz”", icon: icons.externalLink }]}
          />
          <CommandPalette inline groups={groups} defaultQuery="zzz" />
        </div>
      </StateSection>
      <StateSection title="Loading groups, and while its own code loads">
        <div className="flex flex-col gap-24">
          <CommandPalette inline groups={[{ label: "Keys", items: [], loading: true }, groups[1]!]} />
          <div className="relative h-560 overflow-hidden contain-layout">
            <CommandPalettePending query="log" />
          </div>
        </div>
      </StateSection>
      <StateSection title="Without the line at the foot">
        <CommandPalette inline keyHints={false} counts groups={groups} defaultQuery="l" />
      </StateSection>
    </>
  );
}
