import { Avatar, Button, Menu, SearchMenu, icons } from "@logicplanes/kaeso-ui";
import { keys } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Menu",
  description: "What can be done with one thing, or a few choices, behind one button: the three dots of a key, the account, the columns of a table.",
  group: "Layers",
  entry: "menu",
  import: "Menu, SearchMenu",
  keyboard: [
    ["Enter Space", "Opens and activates"],
    ["Up Down", "Moves; wraps at the ends"],
    ["Home End", "First and last item"],
    ["Type", "Jumps to an item; with a search it narrows the list"],
    ["Right", "Opens a submenu"],
    ["Shift F10", "Opens the menu of a focused row that has one for the right button"],
    ["Escape", "Closes and returns focus"],
  ],
  a11y: [
    "role=menu with menuitem, menuitemcheckbox and menuitemradio.",
    "Groups of more than seven items get a caption or a separator.",
    "Danger items name the action: “Delete key”.",
    "An item's shortcut and hint describe it; its name is the label alone.",
    "Every action of a menu for the right button must also be reachable another way.",
    "An area with nothing focusable in it becomes a focus stop, so the keyboard can open its menu.",
    "With a search it is a dialog that holds a combobox and its list; the focus stays in the search.",
  ],
  instead: [
    { when: "One value out of many, kept in a form", use: "select" },
    { when: "A few settings, or a small form, behind a button", use: "popover" },
    { when: "One or two actions there is room for", use: "button" },
    { when: "Any page or action, by its name", use: "command-palette" },
  ],
};
export const examples = [
  { id: "actions", title: "Actions of a key", fn: "Actions" },
  { id: "row", title: "On a row, with the right button too", fn: "OnARow" },
  { id: "submenu", title: "A menu in a menu", fn: "Submenu" },
];

export function Actions() {
  return (
    <Menu inline>
      <div className="flex w-360 max-w-full flex-col gap-6">
        <div className="flex h-44 items-center justify-between gap-12 px-12 text-body font-medium text-fg hairline-b">
          checkout-web
          <Menu.Trigger>
            <Button variant="ghost" size="xs" icon={icons.more} aria-label="Key actions" />
          </Menu.Trigger>
        </div>
        <div className="flex justify-end px-12">
          <Menu.Content>
            <Menu.Item icon={icons.edit}>Rename</Menu.Item>
            <Menu.Item icon={icons.copy}>Copy key id</Menu.Item>
            <Menu.Item icon={icons.limit}>Edit limits</Menu.Item>
            <Menu.Item icon={icons.hide}>Disable</Menu.Item>
            <Menu.Item icon={icons.delete} variant="danger">
              Archive key
            </Menu.Item>
          </Menu.Content>
        </div>
      </div>
    </Menu>
  );
}
const rowActions = (
  <Menu.Content>
    <Menu.Item icon={icons.requestLog}>See requests</Menu.Item>
    <Menu.Item icon={icons.copy}>Copy key id</Menu.Item>
    <Menu.Item icon={icons.delete} variant="danger">
      Archive key
    </Menu.Item>
  </Menu.Content>
);
export function OnARow() {
  return (
    <div className="flex w-400 max-w-full flex-col">
      {keys.slice(0, 3).map((k) => (
        <Menu key={k.id} openOn="context">
          <Menu.Trigger>
            <div className="flex h-44 items-center justify-between gap-12 px-12 text-body text-fg hairline-b">
              <span className="truncate font-medium">{k.name}</span>
              <Menu>
                <Menu.Trigger>
                  <Button variant="ghost" size="xs" icon={icons.more} aria-label={`Actions for ${k.name}`} />
                </Menu.Trigger>
                {rowActions}
              </Menu>
            </div>
          </Menu.Trigger>
          {rowActions}
        </Menu>
      ))}
    </div>
  );
}
export function Submenu() {
  return (
    <Menu>
      <Menu.Trigger>
        <Button>Move to project</Button>
      </Menu.Trigger>
      <Menu.Content>
        <Menu.Item icon={icons.project}>Checkout assistant</Menu.Item>
        <Menu.Item icon={icons.project}>Support triage</Menu.Item>
        <Menu.Sub>
          <Menu.SubTrigger icon={icons.organization}>Other organizations</Menu.SubTrigger>
          <Menu.SubContent>
            <Menu.Item>Contoso</Menu.Item>
            <Menu.Item>Fabrikam</Menu.Item>
          </Menu.SubContent>
        </Menu.Sub>
      </Menu.Content>
    </Menu>
  );
}

export const kinds = [
  { name: "Choices", says: "to show or order things: checks for several, one check in a group for one", fn: "Choices" },
  { name: "With a head", says: "where one has to see first whose it is", fn: "Account" },
  { name: "With a search", says: "for more than ten entries, in groups", fn: "Searched" },
];
export const conditions = [
  { name: "Off, with its reason", fn: "Off" },
  { name: "Long names", fn: "LongNames" },
  { name: "Nothing found", fn: "NothingFound" },
];
export function Choices() {
  return (
    <Menu inline>
      <Menu.Content>
        <Menu.Group label="Show">
          <Menu.CheckboxItem defaultChecked>Model</Menu.CheckboxItem>
          <Menu.CheckboxItem defaultChecked>Latency</Menu.CheckboxItem>
          <Menu.CheckboxItem>Provider</Menu.CheckboxItem>
        </Menu.Group>
        <Menu.Separator />
        <Menu.Group label="Density">
          <Menu.RadioGroup defaultValue="default">
            <Menu.RadioItem value="compact">Compact</Menu.RadioItem>
            <Menu.RadioItem value="default">Default</Menu.RadioItem>
          </Menu.RadioGroup>
        </Menu.Group>
      </Menu.Content>
    </Menu>
  );
}
export function Account() {
  return (
    <Menu inline>
      <Menu.Content header={<Menu.Header avatar={<Avatar name="Ada Okafor" size={32} decorative />} name="Ada Okafor" email="ada@northwind.example" />}>
        <Menu.Item icon={icons.settings}>Account settings</Menu.Item>
        <Menu.LinkItem icon={icons.help} href="https://github.com/logicplanes/kaeso" external>
          Documentation
        </Menu.LinkItem>
        <Menu.Separator />
        <Menu.Item icon={icons.signOut}>Sign out</Menu.Item>
      </Menu.Content>
    </Menu>
  );
}
const filters = [
  {
    id: "who",
    label: "Sent by",
    items: [
      { value: "key", label: "Key" },
      { value: "member", label: "Member" },
      { value: "client", label: "Client" },
    ],
  },
  {
    id: "model",
    label: "Model and route",
    items: [
      { value: "model", label: "Model" },
      { value: "provider", label: "Provider" },
      { value: "alias", label: "Alias" },
    ],
  },
];
const search = {
  title: "Add filter",
  placeholder: "Find a filter",
  emptyText: "No filter by that name",
  trigger: <Button leadingIcon={icons.add}>Add filter</Button>,
};
export function Searched() {
  return <SearchMenu inline {...search} groups={filters} onSelect={() => {}} />;
}
export function Off() {
  return (
    <Menu inline>
      <Menu.Content>
        <Menu.Item icon={icons.edit}>Rename</Menu.Item>
        <Menu.Item icon={icons.key} disabled description="Enable the key before you rotate it.">
          Rotate
        </Menu.Item>
      </Menu.Content>
    </Menu>
  );
}
export function LongNames() {
  return (
    <Menu inline>
      <Menu.Content>
        <Menu.Item icon={icons.project} hint="12 keys">
          Checkout assistant for the European storefront and its partners
        </Menu.Item>
        <Menu.Item icon={icons.settings}>Project settings</Menu.Item>
      </Menu.Content>
    </Menu>
  );
}
export function NothingFound() {
  return <SearchMenu inline {...search} groups={[]} onSelect={() => {}} />;
}
export function States() {
  return (
    <>
      <StateSection title="Open menu (items forced: highlighted, pressed, danger, disabled)">
        <div className="h-560">
          <Menu open>
            <Menu.Trigger>
              <Button data-force="open">Key actions</Button>
            </Menu.Trigger>
            <Menu.Content>
              <Menu.Group label="Key">
                <Menu.Item icon={icons.edit} shortcut={["e"]}>
                  Rename
                </Menu.Item>
                <Menu.Item icon={icons.copy} data-force="highlighted">
                  Copy key id
                </Menu.Item>
                <Menu.Item icon={icons.limit} data-force="pressed">
                  Edit limits
                </Menu.Item>
                <Menu.Item icon={icons.limit} description="Rates, budgets and model access.">
                  Edit access
                </Menu.Item>
                <Menu.Item icon={icons.refresh} disabled description="Rotation comes in a later release.">
                  Rotate
                </Menu.Item>
              </Menu.Group>
              <Menu.Separator />
              <Menu.Item variant="danger">Archive key</Menu.Item>
              <Menu.Item icon={icons.delete} variant="danger" data-force="highlighted">
                Delete key
              </Menu.Item>
              <Menu.Item icon={icons.delete} variant="danger" data-force="pressed">
                Delete every key in this project
              </Menu.Item>
            </Menu.Content>
          </Menu>
        </div>
      </StateSection>
      <StateSection title="Checkbox and radio items, an open submenu">
        <div className="h-320">
          <Menu open>
            <Menu.Trigger>
              <Button data-force="open" trailingIcon={icons.chevronDown}>
                Columns
              </Button>
            </Menu.Trigger>
            <Menu.Content>
              <Menu.Group label="Show">
                <Menu.CheckboxItem defaultChecked>Model</Menu.CheckboxItem>
                <Menu.CheckboxItem>Provider</Menu.CheckboxItem>
              </Menu.Group>
              <Menu.Separator />
              <Menu.Group label="Density">
                <Menu.RadioGroup defaultValue="default">
                  <Menu.RadioItem value="compact">Compact</Menu.RadioItem>
                  <Menu.RadioItem value="default">Default</Menu.RadioItem>
                </Menu.RadioGroup>
              </Menu.Group>
            </Menu.Content>
          </Menu>
        </div>
        <div className="h-200">
          <Menu open>
            <Menu.Trigger>
              <Button data-force="open">Move to project</Button>
            </Menu.Trigger>
            <Menu.Content>
              <Menu.Item icon={icons.project}>Checkout assistant</Menu.Item>
              <Menu.Sub open>
                <Menu.SubTrigger icon={icons.organization}>Other organizations</Menu.SubTrigger>
                <Menu.SubContent>
                  <Menu.Item>Contoso</Menu.Item>
                  <Menu.Item>Fabrikam</Menu.Item>
                </Menu.SubContent>
              </Menu.Sub>
            </Menu.Content>
          </Menu>
        </div>
      </StateSection>
      <StateSection title="Header, footer, an external link and a long label">
        <div className="h-480">
          <Menu open>
            <Menu.Trigger>
              <Button data-force="open" variant="ghost" leadingIcon={icons.member}>
                Ada Okafor
              </Button>
            </Menu.Trigger>
            <Menu.Content
              header={
                <Menu.Header avatar={<Avatar name="Ada Okafor" size={40} decorative />} name="Ada Okafor" email="ada.okafor@northwind-laboratories.example" />
              }
              footer="Kaeso · self-hosted"
            >
              <Menu.Item icon={icons.project}>Checkout assistant for the European storefront and its partners</Menu.Item>
              <Menu.Item icon={icons.settings}>Account settings</Menu.Item>
              <Menu.LinkItem icon={icons.help} href="https://github.com/logicplanes/kaeso" external>
                Documentation
              </Menu.LinkItem>
              <Menu.Separator />
              <Menu.Item icon={icons.signOut}>Sign out</Menu.Item>
            </Menu.Content>
          </Menu>
        </div>
      </StateSection>
    </>
  );
}
