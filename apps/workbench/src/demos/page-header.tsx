import { useState, type ReactNode } from "react";
import { AppFrame, PageHeader, List, Tabs, Button, icons } from "@logicplanes/kaeso-ui";
import { keys, models } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "PageHeader",
  description: "The line at the top of a page: what the page is called, the views it has, and what one can do on it.",
  group: "Bars over a list",
  entry: "page-header",
  import: "PageHeader",
  a11y: [
    "The title is the page's h1, and an h2 in a frame that is embedded in another page.",
    "The way back comes before the title and is named after the page it leads to.",
    "A title that is cut short shows its whole text on hover and focus.",
  ],
  instead: [
    { when: "What narrows and sorts a list, under the page's title", use: "toolbar" },
    { when: "The heading of one part of a page and its action", use: "section" },
    { when: "A settings page, whose title stands over its column", use: "app-frame" },
  ],
};
export const examples = [
  { id: "keys", title: "API keys", fn: "Keys" },
  { id: "scrolls", title: "Over content that scrolls: a line appears once something is under it", fn: "Scrolls" },
];
export const kinds = [
  { name: "Views", says: "for a page that holds several lists, each with its count", fn: "Views", wide: true },
  { name: "One leading action", says: "with the others as quiet words beside it", fn: "Leading", wide: true },
  { name: "Equal actions", says: "where nothing is created", fn: "Equal", wide: true },
  { name: "A way back", says: "on a page that another one opened", fn: "Back", wide: true },
];
export const conditions = [
  { name: "More views than fit", fn: "ManyViews" },
  { name: "A name longer than its room", fn: "LongName" },
];

export function Keys() {
  const [shown, setShown] = useState("active");
  const rows = keys.filter((k) => shown === "all" || (k.state === "active") === (shown === "active")).slice(0, 3);
  return (
    <div className="w-full">
      <PageHeader
        title="API keys"
        tabs={
          <Tabs variant="pill" value={shown} onValueChange={setShown}>
            <Tabs.List aria-label="Keys">
              <Tabs.Tab value="active">Active</Tabs.Tab>
              <Tabs.Tab value="archived">Archived</Tabs.Tab>
              <Tabs.Tab value="all">All</Tabs.Tab>
            </Tabs.List>
          </Tabs>
        }
        actions={
          <Button variant="primary" size="sm" leadingIcon={icons.add}>
            Create key
          </Button>
        }
      />
      <List aria-label="Keys" items={rows.map((k) => ({ id: k.id, title: k.name, subtitle: k.owner, meta: k.project }))} />
    </div>
  );
}
export function Scrolls() {
  return (
    <div className="flex h-240 w-full flex-col overflow-hidden rounded-group shadow-frame">
      <PageHeader title="Models" />
      <AppFrame.Body padding="list" tabIndex={0} role="region" aria-label="Models">
        <List aria-label="Models" items={models.map((m) => ({ id: m.id, title: m.name, subtitle: m.model }))} />
      </AppFrame.Body>
    </div>
  );
}

export function Views() {
  return (
    <div className="w-full">
      <PageHeader
        title="Models"
        tabs={
          <Tabs variant="pill" defaultValue="catalogue">
            <Tabs.List aria-label="Models">
              <Tabs.Tab value="catalogue" count={7}>
                Catalogue
              </Tabs.Tab>
              <Tabs.Tab value="aliases" count={4}>
                Aliases
              </Tabs.Tab>
            </Tabs.List>
          </Tabs>
        }
        actions={
          <Button variant="primary" size="sm" leadingIcon={icons.add}>
            Add models
          </Button>
        }
      />
    </div>
  );
}
export function Leading() {
  return (
    <div className="w-full">
      <PageHeader
        title="API keys"
        actions={
          <>
            <Button variant="ghost" size="sm">
              Connect a tool
            </Button>
            <Button variant="primary" size="sm" leadingIcon={icons.add}>
              Create key
            </Button>
          </>
        }
      />
    </div>
  );
}
export function Equal() {
  return (
    <div className="w-full">
      <PageHeader
        title="Request logs"
        actions={
          <>
            <Button size="sm" leadingIcon={icons.download}>
              Export
            </Button>
            <Button size="sm" icon={icons.database} aria-label="Add to dataset" />
          </>
        }
      />
    </div>
  );
}
export function Back() {
  return (
    <div className="w-full">
      <PageHeader
        start={<AppFrame.BackButton label="Back to aliases" href="#" />}
        title="support"
        tabs={
          <Tabs variant="pill" defaultValue="editor">
            <Tabs.List aria-label="Alias views">
              <Tabs.Tab value="editor">Editor</Tabs.Tab>
              <Tabs.Tab value="test">Test</Tabs.Tab>
            </Tabs.List>
          </Tabs>
        }
        actions={
          <Button variant="primary" size="sm">
            Save
          </Button>
        }
      />
    </div>
  );
}

const period = (
  <Button size="sm" leadingIcon={icons.calendar}>
    Last 30 days
  </Button>
);
export function ManyViews() {
  return (
    <div className="w-480 max-w-full">
      <PageHeader
        title="Analytics"
        tabs={
          <Tabs variant="pill" defaultValue="overview">
            <Tabs.List aria-label="Analytics views">
              {["Overview", "Reliability", "Efficiency", "Models", "Keys", "Members", "Breakdown"].map((v) => (
                <Tabs.Tab key={v} value={v.toLowerCase()}>
                  {v}
                </Tabs.Tab>
              ))}
            </Tabs.List>
          </Tabs>
        }
        actions={period}
      />
    </div>
  );
}
export function LongName() {
  return (
    <div className="w-480 max-w-full">
      <PageHeader
        start={<AppFrame.BackButton label="Back to aliases" href="#" />}
        title="checkout-assistant-primary-reply-with-fallbacks-for-peak-traffic"
        tabs={
          <Tabs variant="pill" defaultValue="editor">
            <Tabs.List aria-label="Alias views">
              <Tabs.Tab value="editor">Editor</Tabs.Tab>
              <Tabs.Tab value="test">Test</Tabs.Tab>
            </Tabs.List>
          </Tabs>
        }
        actions={
          <Button variant="primary" size="sm">
            Save
          </Button>
        }
      />
    </div>
  );
}

function Frame({ width = "w-640", children }: { width?: string; children: ReactNode }) {
  return <div className={`${width} rounded-group shadow-frame`}>{children}</div>;
}

export function States() {
  return (
    <>
      <StateSection title="Headers">
        <div className="flex w-640 flex-col gap-16">
          {[<Views key="views" />, <Leading key="leading" />, <Equal key="equal" />, <Back key="back" />].map((header) => (
            <Frame key={header.key}>{header}</Frame>
          ))}
        </div>
      </StateSection>
      <StateSection title="A page's name stays whole beside more tabs than fit, which scroll">
        <Frame>
          <ManyViews />
        </Frame>
      </StateSection>
      <StateSection title="A long German title gives way once the tabs have their least room, 14% of a small header, and shows in full on hover and focus">
        <Frame width="w-480">
          <PageHeader
            title="Anfrageprotokolle für alle Projekte dieser Organisation"
            tabs={
              <Tabs variant="pill" defaultValue="all">
                <Tabs.List aria-label="Protokolle">
                  <Tabs.Tab value="all">Alle</Tabs.Tab>
                  <Tabs.Tab value="errors">Fehler</Tabs.Tab>
                </Tabs.List>
              </Tabs>
            }
            actions={<Button size="sm" icon={icons.filter} aria-label="Filtern" variant="secondary" />}
          />
        </Frame>
      </StateSection>
      <StateSection title="With no room left, the name keeps its first letters and the tabs one of them">
        <Frame width="w-320">
          <LongName />
        </Frame>
      </StateSection>
    </>
  );
}
