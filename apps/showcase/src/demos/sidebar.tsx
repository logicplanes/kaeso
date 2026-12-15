import { useState } from "react";
import { Sidebar, SidebarMeter, AppFrame, PageHeader, Avatar, Button, Menu, icons, type IconData } from "@logicplanes/kaeso-ui";
import { members, org, projects } from "~/fixtures/kaeso";
import { StateSection, forceIn } from "~/lib/states";

export const meta = {
  title: "Sidebar",
  description:
    "The console navigation: the place it is in with its own quiet actions, one 32px row for every destination filled across its width when current, sections that fold and remember, a foot with usage and the person in one row, a quiet resize edge, collapse and a rail of squares.",
  group: "Layout",
  entry: "sidebar",
  import: "Sidebar",
  keyboard: [
    ["[", "Collapses and expands"],
    ["Left Right", "Resize, on the edge"],
    ["Enter", "Collapse, on the edge"],
  ],
  a11y: [
    "The current page has aria-current=page.",
    "In rail mode labels move into tooltips and stay the accessible names.",
    "The place and the switcher are named by what they show; what opening them does is their description.",
    "A collapsed sidebar is inert, so its links leave the tab order.",
  ],
};

type Page = { id: string; label: string; icon: IconData; count?: number };
const general: Page[] = [
  { id: "overview", label: "Overview", icon: icons.overview },
  { id: "usage", label: "Analytics", icon: icons.usage },
  { id: "logs", label: "Request logs", icon: icons.requestLog, count: 128 },
];
const project: Page[] = [
  { id: "keys", label: "Keys", icon: icons.key, count: 6 },
  { id: "models", label: "Models", icon: icons.model },
  { id: "limits", label: "Limits", icon: icons.limit },
];
const organization: Page[] = [
  { id: "members", label: "Members", icon: icons.members, count: 5 },
  { id: "audit", label: "Audit log", icon: icons.audit },
  { id: "settings", label: "Settings", icon: icons.settings },
];
const all = [...general, ...project, ...organization];

function Items({ pages, current, onSelect }: { pages: Page[]; current: string; onSelect: (id: string) => void }) {
  return pages.map((p) => (
    <Sidebar.Item key={p.id} icon={p.icon} active={current === p.id} onClick={() => onSelect(p.id)} {...(p.count === undefined ? {} : { count: p.count })}>
      {p.label}
    </Sidebar.Item>
  ));
}

export function OrgSwitcher() {
  return (
    <Sidebar.Switcher side="bottom" avatar={<Avatar name={org.name} kind="org" size={24} decorative />} label={org.name}>
      <Menu.Group label="Organizations">
        <Menu.Item icon={icons.check}>{org.name}</Menu.Item>
        <Menu.Item>Southwind Retail</Menu.Item>
      </Menu.Group>
      <Menu.Separator />
      <Menu.Item icon={icons.settings} shortcut={[["g"], ["s"]]}>
        Organization settings
      </Menu.Item>
    </Sidebar.Switcher>
  );
}

export function Person({ force }: { force?: string }) {
  const me = members[0]!;
  return (
    <Sidebar.Switcher
      variant="person"
      avatar={<Avatar name={me.name} size={24} decorative />}
      label={me.name}
      caption={me.preset}
      header={<Menu.Header avatar={<Avatar name={me.name} size={40} decorative />} name={me.name} email={me.email} />}
      {...(force ? { "data-force": force } : {})}
    >
      <Menu.Item icon={icons.settings}>Account settings</Menu.Item>
      <Menu.Separator />
      <Menu.Item icon={icons.signOut}>Sign out</Menu.Item>
    </Sidebar.Switcher>
  );
}

function Foot() {
  return (
    <Sidebar.Footer layout="stack">
      <SidebarMeter value={0.36} label="December budget" valueLabel="36%" valueText="36%, $32.40 of $90.00" href="#limits" />
      <Sidebar.FootRow>
        <Person />
        <Sidebar.Action icon={icons.documentation} label="Documentation" href="https://docs.kaeso.app" external />
      </Sidebar.FootRow>
    </Sidebar.Footer>
  );
}

export function ProjectPlace({ force }: { force?: string }) {
  const [current, setCurrent] = useState(projects[0]!.id);
  const name = projects.find((p) => p.id === current)!.name;
  return (
    <Sidebar.Place
      avatar={<Avatar name={name} kind="org" size={20} decorative />}
      label={name}
      aria-label="Switch project"
      {...(force ? { "data-force": force } : {})}
    >
      <Menu.Group label="Projects">
        <Menu.RadioGroup value={current} onValueChange={setCurrent}>
          {projects.map((p, i) => (
            <Menu.RadioItem
              key={p.id}
              value={p.id}
              leading={<Avatar name={p.name} kind="org" size={20} decorative />}
              {...(i === 0 ? { hint: "Default" } : {})}
            >
              {p.name}
            </Menu.RadioItem>
          ))}
        </Menu.RadioGroup>
      </Menu.Group>
      <Menu.Separator />
      <Menu.Item icon={icons.project}>All projects</Menu.Item>
    </Sidebar.Place>
  );
}

function Nav({ current, onSelect, rail = false }: { current: string; onSelect: (id: string) => void; rail?: boolean }) {
  return (
    <Sidebar aria-label="Console">
      <Sidebar.Brand lead={<OrgSwitcher />}>
        <Sidebar.Action icon={icons.search} label="Search" shortcut={["mod", "k"]} />
        {rail ? <Sidebar.RailToggle /> : <Sidebar.CollapseToggle />}
      </Sidebar.Brand>
      <Sidebar.Content>
        <div className="flex flex-col gap-6">
          <ProjectPlace />
          <Sidebar.Group>
            <Items pages={general} current={current} onSelect={onSelect} />
          </Sidebar.Group>
        </div>
        <Sidebar.Group label="Gateway" id="gateway">
          <Items pages={project} current={current} onSelect={onSelect} />
        </Sidebar.Group>
        <Sidebar.Group label="Organization" id="organization">
          <Items pages={organization} current={current} onSelect={onSelect} />
        </Sidebar.Group>
      </Sidebar.Content>
      <Foot />
    </Sidebar>
  );
}

function Console({ rail = false }: { rail?: boolean }) {
  const [current, setCurrent] = useState("logs");
  const title = all.find((p) => p.id === current)!.label;
  return (
    <div className="h-720 w-full overflow-hidden rounded-frame shadow-frame">
      <Sidebar.Provider shortcut={false} defaultRail={rail}>
        <AppFrame fill="parent" sidebar={<Nav current={current} onSelect={setCurrent} rail={rail} />}>
          <PageHeader start={<AppFrame.MenuButton />} title={title} />
          <AppFrame.Body />
        </AppFrame>
      </Sidebar.Provider>
    </div>
  );
}

export const examples = [
  {
    id: "console",
    title: "In the console",
    description:
      "Click an item to move the current page. Collapse with the button in the header, or click the right edge; the button in the page header brings it back, and resting on it peeks.",
    fn: "Expanded",
    minHeight: 760,
  },
  { id: "rail", title: "Rail", description: "Icons only, with labels in tooltips. For narrow tools that keep navigation in view.", fn: "Rail", minHeight: 760 },
];
export function Expanded() {
  return <Console />;
}
export function Rail() {
  return <Console rail />;
}

function DeletionOrgs() {
  const [current, setCurrent] = useState(org.id);
  return (
    <Menu.Group label="Organizations">
      <Menu.RadioGroup value={current} onValueChange={setCurrent}>
        <Menu.RadioItem
          value={org.id}
          leading={<Avatar name={org.name} kind="org" size={20} decorative />}
          description="Deletion on 20 Oct"
          descriptionTone="danger"
        >
          {org.name}
        </Menu.RadioItem>
        <Menu.RadioItem value="org_01J9Z7" leading={<Avatar name="Southwind Retail" kind="org" size={20} decorative />}>
          Southwind Retail
        </Menu.RadioItem>
      </Menu.RadioGroup>
    </Menu.Group>
  );
}

function Still({
  rail = false,
  loading = false,
  switcher,
  place,
  deletion = false,
  groups = false,
  german = false,
  name = org.name,
  meter,
  person,
}: {
  rail?: boolean;
  loading?: boolean;
  switcher?: string;
  place?: string;
  meter?: number;
  person?: string;
  deletion?: boolean;
  groups?: boolean;
  german?: boolean;
  name?: string;
}) {
  const head = (
    <Sidebar.Switcher
      side="bottom"
      avatar={<Avatar name={name} kind="org" size={24} decorative />}
      label={name}
      {...(deletion ? { caption: "Deletion on 20 Oct", captionTone: "danger" as const } : {})}
      {...(switcher ? { "data-force": switcher } : {})}
    >
      {deletion ? (
        <>
          <DeletionOrgs />
          <Menu.Separator />
          <Menu.Item icon={icons.settings}>Organization settings</Menu.Item>
        </>
      ) : (
        <Menu.Item>{org.name}</Menu.Item>
      )}
    </Sidebar.Switcher>
  );
  return (
    <div className={groups ? "h-560 overflow-hidden rounded-frame bg-chrome shadow-frame" : "h-480 overflow-hidden rounded-frame bg-chrome shadow-frame"}>
      <Sidebar.Provider shortcut={false} defaultRail={rail}>
        <Sidebar aria-label="Console" resizable={false}>
          <Sidebar.Brand lead={head}>{rail ? <Sidebar.RailToggle /> : <Sidebar.CollapseToggle />}</Sidebar.Brand>
          <Sidebar.Content>
            {loading ? (
              <Sidebar.Loading rows={6} />
            ) : german ? (
              <Sidebar.Group label="Organisation">
                <Sidebar.Item icon={icons.overview}>Übersicht</Sidebar.Item>
                <Sidebar.Item icon={icons.requestLog} active>
                  Anfrageprotokolle und Nutzungsauswertungen
                </Sidebar.Item>
                <Sidebar.Item icon={icons.key} data-force="focus">
                  Schlüssel für Dienstkonten und Automatisierungen
                </Sidebar.Item>
              </Sidebar.Group>
            ) : groups ? (
              <>
                <div className="flex flex-col gap-4">
                  <ProjectPlace {...(place ? { force: place } : {})} />
                  <Sidebar.Group>
                    <Sidebar.Item icon={icons.requestLog} active count={128}>
                      Request logs
                    </Sidebar.Item>
                    <Sidebar.Item icon={icons.usage} active data-force="hover">
                      Usage
                    </Sidebar.Item>
                    <Sidebar.Item icon={icons.key} data-force="hover">
                      Keys
                    </Sidebar.Item>
                    <Sidebar.Item icon={icons.model} data-force="focus">
                      Models
                    </Sidebar.Item>
                    <Sidebar.Item icon={icons.project} depth={1}>
                      {projects[0]!.name}
                    </Sidebar.Item>
                    <Sidebar.Item depth={2}>Staging</Sidebar.Item>
                  </Sidebar.Group>
                </div>
                <Sidebar.Group label="Organization" collapsible={false}>
                  <Sidebar.Item icon={icons.members} count={5}>
                    Members
                  </Sidebar.Item>
                </Sidebar.Group>
                <div ref={forceIn("button[aria-expanded]", "focus")}>
                  <Sidebar.Group label="Archive" defaultOpen={false}>
                    <Sidebar.Item icon={icons.stack}>Old keys</Sidebar.Item>
                  </Sidebar.Group>
                </div>
                <div ref={forceIn("button[aria-expanded]", "hover")}>
                  <Sidebar.Group label="Settings">
                    <Sidebar.Item icon={icons.settings}>General</Sidebar.Item>
                    <Sidebar.Item icon={icons.audit}>Audit log</Sidebar.Item>
                  </Sidebar.Group>
                </div>
              </>
            ) : (
              <div className="flex flex-col gap-4">
                <ProjectPlace {...(place ? { force: place } : {})} />
                <Sidebar.Group>
                  <Sidebar.Item icon={icons.overview} active>
                    Overview
                  </Sidebar.Item>
                  <Sidebar.Item icon={icons.usage} data-force={place ? "hover" : undefined}>
                    Analytics
                  </Sidebar.Item>
                  <Sidebar.Item icon={icons.requestLog} count={128}>
                    Request logs
                  </Sidebar.Item>
                  <Sidebar.Item icon={icons.update} tag="New">
                    Updates
                  </Sidebar.Item>
                  <Sidebar.Item leading={<Avatar name={projects[1]!.name} kind="org" size={20} decorative />}>{projects[1]!.name}</Sidebar.Item>
                  <Sidebar.Item quiet>View all</Sidebar.Item>
                </Sidebar.Group>
              </div>
            )}
          </Sidebar.Content>
          <Sidebar.Footer layout="stack">
            {meter !== undefined && (
              <SidebarMeter
                value={meter}
                label="December budget"
                valueLabel={`${Math.round(meter * 100)}%`}
                valueText={`${Math.round(meter * 100)}%, $${(meter * 90).toFixed(2)} of $90.00`}
                href="#limits"
                {...(meter >= 1 ? { "data-force": "hover" } : {})}
              />
            )}
            <Sidebar.FootRow>
              <Person {...(person ? { force: person } : {})} />
              <Sidebar.Action icon={icons.documentation} label="Documentation" href="https://docs.kaeso.app" external />
            </Sidebar.FootRow>
          </Sidebar.Footer>
        </Sidebar>
      </Sidebar.Provider>
    </div>
  );
}
export function States() {
  return (
    <>
      <StateSection title="The switcher's menu">
        <div className="h-320">
          <Menu open>
            <Menu.Trigger>
              <Button data-force="open">Northwind Labs</Button>
            </Menu.Trigger>
            <Menu.Content>
              <DeletionOrgs />
              <Menu.Separator />
              <Menu.Item icon={icons.settings}>Organization settings</Menu.Item>
            </Menu.Content>
          </Menu>
        </div>
      </StateSection>
      <StateSection title="Items, groups and rail">
        <div className="flex items-start gap-24">
          <Still groups />
          <Still rail />
        </div>
      </StateSection>
      <StateSection title="Loading, the place and the switcher">
        <div className="flex gap-24">
          <Still loading switcher="hover" />
          <Still switcher="open" place="hover" />
        </div>
      </StateSection>
      <StateSection title="The foot: usage, near and over, and the person">
        <div className="flex gap-24">
          <Still meter={0.36} />
          <Still meter={0.86} person="hover" />
          <Still meter={1.04} person="open" />
          <Still meter={0.36} rail />
        </div>
      </StateSection>
      <StateSection title="Scheduled for deletion">
        <div className="flex gap-24">
          <Still deletion />
          <Still deletion rail />
          <Still deletion switcher="open" name="Northwind Labs Research and Development" />
        </div>
      </StateSection>
      <StateSection title="Long German labels">
        <div className="flex">
          <Still german />
        </div>
      </StateSection>
    </>
  );
}
