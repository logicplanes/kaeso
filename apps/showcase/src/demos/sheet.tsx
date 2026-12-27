import { useState } from "react";
import {
  Button,
  DataTable,
  Empty,
  Input,
  KeyDisplay,
  KeyValue,
  Menu,
  RequestTimeline,
  Section,
  Sheet,
  Skeleton,
  StatusCode,
  Textarea,
  col,
  icons,
  type ColumnDef,
} from "@logicplanes/kaeso-ui";
import { NOW, keys, type KeyRow } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Sheet",
  description: "Everything about one row, from the edge of the window, while the list it came from stays in sight: a key, a member, a request.",
  group: "Layers",
  entry: "sheet",
  import: "Sheet",
  keyboard: [
    ["Escape", "Closes"],
    ["Tab", "Moves within a sheet that waits; one beside a list comes after the page's own controls"],
  ],
  a11y: [
    "A dialog; its title names it. The line under the title, such as an id, is read with its content.",
    "Apps make it URL-addressable so links can open it.",
    "A sheet that isn't modal leaves the focus on the row that opened it and stays open when the page behind it is pressed, so the next row can fill it.",
    "Closing it brings the focus back to what opened it.",
  ],
  instead: [
    { when: "A question, or a form that was asked for by a button", use: "dialog" },
    { when: "A few choices that belong to one button", use: "popover" },
    { when: "A little more about a row, in its place", use: "collapsible" },
  ],
};

export const examples = [
  { id: "beside", title: "Beside its list", fn: "BesideItsList" },
  { id: "inspector", title: "At the edge of the window", fn: "Inspector" },
];

const columns: ColumnDef<KeyRow, any>[] = [
  col.text({ id: "name", header: "Key", size: 180, priority: 1, grow: true }, (k) => k.name),
  col.text({ id: "owner", header: "Owner", size: 160, priority: 2 }, (k) => k.owner),
  col.relative({ id: "used", header: "Last used", size: 120, priority: 2 }, (k) => k.lastUsed, { now: NOW }),
];
function KeyActions() {
  return (
    <Menu>
      <Menu.Trigger>
        <Button variant="ghost" size="sm" icon={icons.more} aria-label="Key actions" />
      </Menu.Trigger>
      <Menu.Content align="end">
        <Menu.Item icon={icons.edit}>Rename</Menu.Item>
        <Menu.Item icon={icons.delete} variant="danger">
          Archive
        </Menu.Item>
      </Menu.Content>
    </Menu>
  );
}
function KeyFacts({ of }: { of: KeyRow }) {
  return (
    <div className="flex flex-col gap-24">
      <KeyValue
        items={[
          { label: "For", value: of.owner },
          { label: "Project", value: of.project },
          { label: "Id", value: of.id, copy: of.id, mono: true },
        ]}
      />
      <Section title="Limits" spacing="none" actions={<Button variant="ghost">Add limit</Button>}>
        <p className="text-body text-fg-secondary">No limits on this key; its owner's and the project's limits apply.</p>
      </Section>
    </div>
  );
}
export function BesideItsList() {
  const [open, setOpen] = useState<KeyRow | undefined>(keys[0]);
  return (
    <div className="relative w-full">
      <DataTable aria-label="Keys" data={keys} columns={columns} getRowId={(k) => k.id} activeRowId={open?.id} onRowClick={setOpen} />
      <div className="h-280" />
      {open && (
        <div className="absolute top-0 right-0 z-40 max-w-full">
          <Sheet
            inline
            onOpenChange={() => setOpen(undefined)}
            title={open.name}
            subtitle={<KeyDisplay redacted={open.redacted} state={open.state} />}
            actions={<KeyActions />}
          >
            <KeyFacts key={open.id} of={open} />
          </Sheet>
        </div>
      )}
    </div>
  );
}

const request = (
  <div className="flex flex-col gap-24">
    <RequestTimeline ttfbMs={412} totalMs={1840} />
    <KeyValue
      items={[
        { label: "Status", value: <StatusCode code={200} showText /> },
        { label: "Model", value: "claude-sonnet-5-6", mono: true, copy: "claude-sonnet-5-6" },
        { label: "Key", value: "checkout-web" },
        { label: "Tokens", value: "4,812 in · 612 out" },
        { label: "Cost", value: "$0.023616" },
      ]}
    />
  </div>
);
export function Inspector() {
  return (
    <Sheet
      trigger={<Button>Open request</Button>}
      title="POST /v1/messages"
      subtitle="req_01JAR4X2KQ"
      size="md"
      modal={false}
      actions={<Button variant="ghost" size="sm" icon={icons.copy} aria-label="Copy request id" />}
    >
      {request}
    </Sheet>
  );
}

export const kinds = [
  { name: "To look at", says: "one row after another, while the page beside it stays in use", fn: "ToLookAt" },
  { name: "To change", says: "something longer, with the way to save it always in reach", fn: "ToChange" },
];
export const conditions = [
  { name: "Loading", fn: "Loading" },
  { name: "Gone", fn: "Gone" },
];
export function ToLookAt() {
  return (
    <Sheet
      inline
      modal={false}
      title="POST /v1/messages"
      subtitle="req_01JAR4X2KQ"
      actions={<Button variant="ghost" size="sm" icon={icons.copy} aria-label="Copy request id" />}
    >
      {request}
    </Sheet>
  );
}
export function ToChange() {
  return (
    <Sheet inline title="Support lead">
      <RoleForm />
    </Sheet>
  );
}
function RoleForm() {
  const [name, setName] = useState("Support lead");
  return (
    <div className="flex flex-col gap-16">
      <Input label="Name" value={name} onChange={(e) => setName(e.target.value)} />
      <Textarea label="Description" defaultValue="Calls models and reads request logs and usage to help customers" />
      <KeyValue
        layout="stacked"
        items={[
          { label: "Applies to", value: "A project" },
          { label: "Size", value: "8 rights" },
          { label: "Held by", value: "3 members" },
        ]}
      />
      <Sheet.Footer>
        <Button onClick={() => setName("Support lead")}>Cancel</Button>
        <Button variant="primary">Save role</Button>
      </Sheet.Footer>
    </div>
  );
}
export function Loading() {
  return (
    <Sheet inline title="checkout-web">
      <Skeleton announce shape="fields" />
    </Sheet>
  );
}
export function Gone() {
  return (
    <Sheet inline title="Key">
      <Empty size="md" icon={icons.key} title="This key doesn't exist or was removed." actions={<Button>Back to keys</Button>} />
    </Sheet>
  );
}

export function States() {
  return (
    <>
      <StateSection title="A request">
        <ToLookAt />
      </StateSection>
      <StateSection title="Long title and id, with a footer">
        <Sheet
          inline
          title="POST /v1/organizations/org_01J9Z5A/projects/proj_01J9Z5A/keys"
          subtitle="req_01JAR4X2KQZ8M3N7P5V6W9Y2T4"
          actions={<Button variant="ghost" size="sm" icon={icons.copy} aria-label="Copy request id" />}
          footer={
            <>
              <Button>Copy as curl</Button>
              <Button variant="primary">Replay request</Button>
            </>
          }
        >
          {request}
        </Sheet>
      </StateSection>
      <StateSection title="More below the footer's line">
        <ToChange />
      </StateSection>
      <StateSection title="Loading">
        <Loading />
      </StateSection>
      <StateSection title="Gone">
        <Gone />
      </StateSection>
    </>
  );
}
