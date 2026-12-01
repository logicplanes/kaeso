import { Empty, Button, InsetContent, Link, icons } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Empty",
  description: "Every state of a place with nothing to show: a title, one sentence, one action.",
  group: "Components",
  entry: "empty",
  import: "Empty",
};
export const examples = [
  { id: "page", title: "In a page", fn: "Page" },
  { id: "filtered", title: "Nothing matches", fn: "Filtered", description: "The filter is the reason, so the action clears it." },
  { id: "error", title: "Couldn't load", fn: "LoadError", description: "What failed, the gateway's reason and a way to try again." },
  { id: "card", title: "In a card", fn: "InCard", description: "At the top of the card, on its text edge, never centered in a tall box." },
  { id: "compact", title: "In a table", fn: "Compact" },
];
export function Page() {
  return (
    <Empty
      icon={icons.key}
      title="No keys yet"
      description="Keys let apps call the gateway; each request names one."
      actions={
        <>
          <Button variant="primary" leadingIcon={icons.add}>
            Create key
          </Button>
          <Link variant="action" href="https://docs.kaeso.app/console/api-keys" external>
            Read about keys
          </Link>
        </>
      }
    />
  );
}
export function Filtered() {
  return (
    <Empty
      size="md"
      icon={icons.search}
      title="No keys match “ci-runner”"
      description="Search names and key prefixes, or clear the search."
      actions={<Button>Clear search</Button>}
    />
  );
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
export function InCard() {
  return (
    <div className="w-320 rounded-group bg-raised shadow-xs">
      <InsetContent>
        <Empty
          size="sm"
          title="No requests yet"
          description="Requests show here as apps call the gateway."
          actions={
            <Link variant="action" href="#">
              Create a key
            </Link>
          }
        />
      </InsetContent>
    </div>
  );
}
export function Compact() {
  return <Empty size="compact" title="No requests match" description="Try a wider time range." />;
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
            actions={<Button variant="primary">Add models</Button>}
          />
          <Empty size="md" title="No pending invitations" description="Accepted, revoked and expired invitations are under All." />
          <Compact />
        </div>
      </StateSection>
      <StateSection title="Kinds">
        <div className="flex w-560 flex-col gap-24">
          <Filtered />
          <LoadError />
          <Empty
            size="md"
            icon={icons.security}
            title="You can't see the providers here"
            description="Seeing provider keys needs View provider keys; ask Ada Okafor for it."
          />
          <Empty size="compact" tone="error" title="Couldn't load these rows" actions={<Button size="sm">Try again</Button>} />
        </div>
      </StateSection>
      <StateSection title="In a card">
        <div className="flex flex-col gap-24">
          <InCard />
          <div className="w-560 rounded-group bg-raised shadow-xs">
            <InsetContent>
              <Empty size="md" title="No pending invitations" description="Accepted, revoked and expired invitations are under All." />
            </InsetContent>
          </div>
        </div>
      </StateSection>
    </>
  );
}
