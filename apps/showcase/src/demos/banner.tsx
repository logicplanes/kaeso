import { Banner, Button, InsetContent, List, PageHeader, SettingsGroup, SettingsRow, Switch, icons } from "@logicplanes/kaeso-ui";
import { keys } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Banner",
  description: "Says what holds for a page right now, and stays until that changes.",
  group: "Messages",
  entry: "banner",
  import: "Banner",
  a11y: ["Danger banners are alerts; others are status regions.", "Only informational banners can be dismissed."],
  instead: [
    { when: "The answer to what somebody just did", use: "toast" },
    { when: "One field is wrong", use: "field" },
    { when: "There is nothing to show", use: "empty" },
    { when: "Somebody has to decide before going on", use: "alert-dialog" },
  ],
};
export const examples = [
  { id: "list", title: "Above a list", fn: "OverList", minHeight: 360 },
  { id: "settings", title: "Among settings", fn: "AmongSettings" },
];
export const kinds = [
  { name: "A fact", says: "with nothing to do about it", fn: "Fact" },
  { name: "News", says: "that can be put away once read", fn: "News" },
  { name: "A warning", says: "to look at soon, with the way to do it", fn: "Warning" },
  { name: "A danger", says: "when something has stopped or will be lost", fn: "Danger" },
  { name: "A success", says: "that is worth keeping in view", fn: "Success" },
  { name: "Across the top", says: "for what holds on every page", fn: "Full", wide: true },
];
export const conditions = [
  { name: "Waiting", fn: "Waiting" },
  { name: "Action at work", fn: "Restoring" },
  { name: "Little room", fn: "Narrow" },
];
export function OverList() {
  return (
    <div className="w-full">
      <Banner layout="list" tone="warning" title="2 keys expire this week" actions={<Button size="sm">Show them</Button>}>
        Apps that use them get no answers after that.
      </Banner>
      <List aria-label="Keys" items={keys.slice(0, 4).map(({ id, name }) => ({ id, title: name }))} />
    </div>
  );
}
export function AmongSettings() {
  return (
    <div className="flex w-560 max-w-full flex-col gap-24">
      <Banner title="This install doesn't send email">None of these reach you; ask an instance admin to set up SMTP.</Banner>
      <InsetContent>
        <SettingsGroup>
          <SettingsRow
            title="Budget alerts"
            description="When a budget reaches one of its alerts."
            control={<Switch aria-label="Budget alerts" defaultChecked />}
          />
          <SettingsRow title="Provider keys" description="When a provider refuses a key." control={<Switch aria-label="Provider keys" defaultChecked />} />
        </SettingsGroup>
      </InsetContent>
    </div>
  );
}
export function Fact() {
  return <Banner>Content logging is off for this project.</Banner>;
}
export function News() {
  return (
    <Banner tone="info" title="New models are available" actions={<Button size="sm">Review</Button>} onDismiss={() => undefined}>
      KPMR added 4 models since the last sync.
    </Banner>
  );
}
export function Warning() {
  return (
    <Banner tone="warning" actions={<Button size="sm">Extend</Button>}>
      This key expires in 5 days.
    </Banner>
  );
}
export function Danger() {
  return (
    <Banner tone="danger" title="The provider refuses this key">
      Requests to its models fail until someone replaces it.
    </Banner>
  );
}
export function Success() {
  return <Banner tone="success">Single sign-on is on for northwind.example.</Banner>;
}
export function Waiting() {
  return <Banner loading>Waiting for the first event; use the client once.</Banner>;
}
export function Restoring() {
  return (
    <Banner
      tone="danger"
      title="Scheduled for deletion"
      actions={
        <Button size="sm" loading>
          Restore
        </Button>
      }
    >
      Its keys stopped working.
    </Banner>
  );
}
export function Narrow() {
  return (
    <div className="w-320 max-w-full">
      <Deletion layout="inline" />
    </div>
  );
}
export function Tones() {
  return (
    <div className="flex w-560 max-w-full flex-col gap-12">
      <News />
      <Warning />
      <Danger />
      <Success />
      <Fact />
    </div>
  );
}

function Deletion({ loading = false, layout = "full" }: { loading?: boolean; layout?: "full" | "inline" }) {
  return (
    <Banner
      layout={layout}
      tone="danger"
      title="This organization is scheduled for deletion"
      actions={
        <Button size="sm" loading={loading}>
          Restore organization
        </Button>
      }
    >
      Its keys stopped working; on 20 Oct 2026 it is deleted for good.
    </Banner>
  );
}

function Panel({ loading = false }: { loading?: boolean }) {
  return (
    <div className="w-full rounded-frame bg-chrome p-8 shadow-frame">
      <div className="overflow-hidden rounded-panel bg-panel">
        <Deletion loading={loading} />
        <PageHeader title="Request logs" actions={<Button size="sm">Export</Button>} />
      </div>
    </div>
  );
}

export function Full() {
  return <Panel />;
}
export function States() {
  return (
    <>
      <StateSection title="Tones">
        <Tones />
      </StateSection>
      <StateSection title="Inline: text only, a title, actions, two actions, a long title">
        <div className="flex w-560 max-w-full flex-col gap-12">
          <Banner tone="warning" actions={<Button size="sm">Extend</Button>}>
            This key expires in 5 days.
          </Banner>
          <Banner tone="info" title="Usage is recorded from 1 Oct" onDismiss={() => undefined}>
            Earlier requests are in the request logs but not in the usage charts. Exports cover the same period.
          </Banner>
          <Banner
            tone="warning"
            title="Monthly budget at 90%"
            actions={
              <>
                <Button size="sm">View usage</Button>
                <Button size="sm" variant="primary">
                  Raise budget
                </Button>
              </>
            }
          >
            Checkout assistant has used $450 of $500 this month.
          </Banner>
          <Banner
            tone="danger"
            title="This organization is scheduled for deletion, along with its 3 projects, 11 keys and request logs"
            actions={<Button size="sm">Restore organization</Button>}
          >
            Its keys stopped working; on 20 Oct 2026 it is deleted for good.
          </Banner>
        </div>
      </StateSection>
      <StateSection title="Above a list, among settings">
        <div className="flex flex-col gap-24">
          <OverList />
          <AmongSettings />
        </div>
      </StateSection>
      <StateSection title="Waiting, a word too long">
        <div className="flex w-400 max-w-full flex-col gap-12">
          <Waiting />
          <Banner tone="danger" title={`Couldn't reach https://${"checkout-production-".repeat(4)}example.com`}>
            {`${"req_01masy42f6e3hsvexc5gmd4mqe".repeat(3)}`}
          </Banner>
        </div>
      </StateSection>
      <StateSection title="Neutral with dismiss, one line with and without an action, a custom icon">
        <div className="flex w-560 flex-col gap-12">
          <Banner onDismiss={() => undefined}>Maintenance is planned for Sunday from 02:00 to 03:00 UTC.</Banner>
          <Banner tone="success">The provider key works.</Banner>
          <Banner tone="success" actions={<Button size="sm">Send a request</Button>}>
            The provider key works.
          </Banner>
          <Banner tone="info" icon={icons.update}>
            A new version of Kaeso installs by itself in the next update window.
          </Banner>
          <Banner tone="info" icon={icons.update} actions={<Button size="sm">Update now</Button>}>
            A new version of Kaeso waits for you to install it.
          </Banner>
        </div>
      </StateSection>
      <StateSection title="Full width over a page header: rest, restoring">
        <div className="flex w-560 max-w-full flex-col gap-24">
          <Panel />
          <Panel loading />
        </div>
      </StateSection>
      <StateSection title="Narrow (a phone): the action under the text, at its left edge">
        <div className="flex flex-col gap-24">
          <div className="w-360">
            <Panel />
          </div>
          <div className="w-360">
            <News />
          </div>
          {["2 models shut down soon", "2 Modelle werden bald abgeschaltet"].map((title) => (
            <div key={title} className="w-360">
              <Banner tone="warning" title={title} actions={<Button size="sm">Show</Button>} />
            </div>
          ))}
        </div>
      </StateSection>
    </>
  );
}
