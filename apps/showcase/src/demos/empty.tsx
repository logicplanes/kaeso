import { useRef, useState } from "react";
import { Empty, Button, InsetContent, Input, Link, List, Section, Toolbar, icons } from "@logicplanes/kaeso-ui";
import { keys } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Empty",
  description: "What a page, a list or a card says while it has nothing to show.",
  group: "Messages",
  entry: "empty",
  import: "Empty",
  a11y: [
    "A page's message is a heading, so it is found by jumping from heading to heading; a line in a section is plain text.",
    "What couldn't load is announced at once.",
  ],
  instead: [
    { when: "The rows are still on their way", use: "skeleton" },
    { when: "The page has something to show, and something to say about it", use: "banner" },
    { when: "The answer to what somebody just did", use: "toast" },
  ],
};
export const examples = [
  { id: "list", title: "Where a list would be", fn: "InList", minHeight: 420 },
  {
    id: "filtered",
    title: "Nothing matches",
    fn: "Filtered",
    description: "The search is the reason, so the action clears it.",
    minHeight: 420,
  },
];
export const kinds = [
  { name: "A page's list", says: "with the place's icon, two fifths down its room", fn: "InList", wide: true },
  { name: "A section", says: "one quiet line, the action on the heading's line", fn: "InSection", wide: true },
  { name: "A settings page", says: "a card of its own, with the action in it", fn: "InSettings", wide: true },
  { name: "A page", says: "without a list, under its own icon", fn: "Page" },
  { name: "A chart", says: "small, in the middle of its room", fn: "InChart" },
];
export const conditions = [
  { name: "Couldn't load", fn: "LoadError" },
  { name: "Couldn't load, in a section", fn: "LineError" },
  { name: "Not allowed", fn: "NotAllowed" },
];
export function InList() {
  return (
    <List
      aria-label="Keys"
      items={[]}
      empty={
        <Empty
          icon={icons.key}
          title="No keys yet"
          description="Apps send a key with every request; each key gets its own limits and logs."
          actions={
            <>
              <Button size="sm" variant="primary" leadingIcon={icons.add}>
                Create key
              </Button>
              <Link variant="action" href="https://docs.kaeso.app/console/api-keys" external>
                Read about keys
              </Link>
            </>
          }
        />
      }
    />
  );
}
export function InSettings() {
  return (
    <div className="w-full">
      <Section spacing="settings" className="first:mt-0" title="Endpoints">
        <Empty
          size="card"
          icon={icons.api}
          title="No webhooks yet"
          description="Add one to post budget alerts, refused provider keys and more to a URL of yours."
          actions={
            <Button size="sm" variant="primary" leadingIcon={icons.add}>
              Add webhook
            </Button>
          }
        />
      </Section>
    </div>
  );
}
export function Filtered() {
  const search = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("invoices");
  const clear = () => {
    setQuery("");
    search.current?.focus();
  };
  return (
    <div className="w-full">
      <Toolbar aria-label="Keys">
        <Input ref={search} type="search" size="sm" aria-label="Search keys" value={query} onChange={(e) => setQuery(e.target.value)} onClear={clear} />
      </Toolbar>
      <List
        aria-label="Keys"
        items={keys
          .filter((k) => k.name.includes(query.trim()))
          .slice(0, 5)
          .map(({ id, name }) => ({ id, title: name }))}
        empty={
          <Empty
            title={`No keys match “${query.trim()}”`}
            description="Search by another name or the start of a key."
            actions={
              <Button size="sm" onClick={clear}>
                Clear search
              </Button>
            }
          />
        }
      />
    </div>
  );
}
export function Page() {
  return (
    <Empty
      icon={icons.code}
      title="No models to try yet"
      description="Models in this project's catalogue that you may call appear here."
      actions={
        <Button size="sm" variant="primary" leadingIcon={icons.add}>
          Add models
        </Button>
      }
    />
  );
}
export function InSection() {
  return (
    <div className="w-560 max-w-full">
      <InsetContent>
        <Section
          title="Guardrails"
          spacing="none"
          actions={
            <Button size="sm" variant="quiet">
              Choose
            </Button>
          }
        >
          <Empty size="compact" title="No guardrails; requests go to models unchecked." />
        </Section>
      </InsetContent>
    </div>
  );
}
export function InChart() {
  return <Empty size="sm" title="No requests yet" description="They show here as apps call the gateway." />;
}
export function LoadError() {
  return (
    <Empty
      size="md"
      tone="error"
      icon={icons.warning}
      title="Couldn't load the keys"
      description="The gateway didn't answer in time."
      actions={
        <Button leadingIcon={icons.retry} size="sm">
          Try again
        </Button>
      }
    />
  );
}
export function LineError() {
  return (
    <div className="w-400 max-w-full">
      <Empty
        size="compact"
        tone="error"
        title="Couldn't load the versions"
        description="The gateway didn't answer in time."
        actions={
          <Button leadingIcon={icons.retry} size="sm">
            Try again
          </Button>
        }
      />
    </div>
  );
}
export function NotAllowed() {
  return (
    <Empty
      size="md"
      icon={icons.security}
      title="You can't see the providers here"
      description="Seeing provider keys needs View provider keys; ask Ada Okafor for it."
    />
  );
}
export function States() {
  return (
    <>
      <StateSection title="Sizes">
        <div className="flex w-560 flex-col gap-24">
          <Page />
          <Empty
            size="md"
            icon={icons.model}
            title="No models yet"
            description="Requests may only name models in this project's catalogue."
            actions={
              <Button size="sm" variant="primary">
                Add models
              </Button>
            }
          />
          <InChart />
          <Empty size="compact" title="No versions yet; add the first one." />
          <Empty size="compact" title="No requests match" description="Try a wider time range." actions={<Button size="sm">Clear filters</Button>} />
        </div>
      </StateSection>
      <StateSection title="Kinds">
        <div className="flex w-560 flex-col gap-24">
          <LoadError />
          <NotAllowed />
          <LineError />
        </div>
      </StateSection>
      <StateSection title="In a settings column">
        <div className="flex w-560 flex-col gap-24">
          <InSection />
          <InsetContent>
            <List
              aria-label="Webhooks"
              items={[]}
              empty={<Empty title="No webhooks yet" description="Add one to post budget alerts, refused provider keys and more to a URL of yours." />}
            />
            <Empty
              size="compact"
              tone="error"
              title="Couldn't load the webhooks"
              description="The gateway didn't answer in time."
              actions={<Button size="sm">Try again</Button>}
            />
          </InsetContent>
        </div>
      </StateSection>
      <StateSection title="Long words">
        <div className="w-320">
          <Empty
            size="md"
            title={`No keys match “${"checkout-production-europe-west-".repeat(3)}”`}
            description="Search by another name or the start of a key."
            actions={<Button size="sm">Clear search</Button>}
          />
        </div>
      </StateSection>
    </>
  );
}
