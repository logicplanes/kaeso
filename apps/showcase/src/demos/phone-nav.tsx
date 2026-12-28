import { useState, type ReactNode } from "react";
import { Avatar, Button, PhoneNav, PhoneNavPending, SWATCHES, SiteNav, icons, type IconData, type SiteNavFamily } from "@logicplanes/kaeso-ui";
import { members, org, projects } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Phone navigation",
  description: "The menu of an app or a site on a phone: it fills the screen with the pages, a search and, in the thumb's reach, the areas of the app.",
  group: "Frame",
  entry: "phone-nav",
  import: "PhoneNav, PhoneNavPending, SiteNav",
  keyboard: [["Escape", "Empties the search field, then closes the menu"]],
  a11y: [
    "The page one is on has aria-current=page; the area shown has aria-pressed.",
    "Every area keeps its name for screen readers where only its picture fits.",
    "Every row and area is at least 44px high, the pages of a site 40px.",
    "What the search found is said once typing rests.",
  ],
  instead: [
    { when: "The same app on a computer or a tablet", use: "app-sidebar" },
    { when: "The same site on a computer or a tablet", use: "sidebar" },
    { when: "The views of one page", use: "tabs" },
  ],
};

type Page = { id: string; label: string; icon: IconData; mark?: string };
const home: Page[] = [
  { id: "organization", label: "Overview", icon: icons.overview },
  { id: "providers", label: "Providers", icon: icons.provider },
];
const daily: Page[] = [
  { id: "overview", label: "Overview", icon: icons.overview },
  { id: "analytics", label: "Analytics", icon: icons.usage },
  { id: "logs", label: "Request logs", icon: icons.requestLog },
  { id: "playground", label: "Playground", icon: icons.playground },
];
const gateway: Page[] = [
  { id: "keys", label: "API keys", icon: icons.key },
  { id: "models", label: "Models", icon: icons.model },
  { id: "tools", label: "Tools", icon: icons.tools },
  { id: "limits", label: "Limits", icon: icons.limit, mark: "a budget is over 90% used" },
];
const account: Page[] = [
  { id: "profile", label: "Profile", icon: icons.member },
  { id: "notifications", label: "Notifications", icon: icons.notification },
  { id: "appearance", label: "Appearance", icon: icons.themeSystem },
];
const organization: Page[] = [
  { id: "general", label: "General", icon: icons.settings },
  { id: "members", label: "Members", icon: icons.members },
  { id: "guardrails", label: "Guardrails", icon: icons.guardrail },
  { id: "audit-log", label: "Audit log", icon: icons.audit },
];
const project = [...daily, ...gateway];
const settings = [...account, ...organization];
const organizations = [org.name, "Southwind Retail"];

type Area = "home" | "project" | "settings";

function Console({ start = "project", typed = "" }: { start?: Area; typed?: string }) {
  const [area, setArea] = useState<Area>(start);
  const [page, setPage] = useState(start === "settings" ? "members" : start === "home" ? "organization" : "logs");
  const [current, setCurrent] = useState(0);
  // What takes the pages' place: the other projects, or from the settings the other organizations.
  const [elsewhere, setElsewhere] = useState(false);
  const [query, setQuery] = useState(typed);
  const me = members[0]!;
  const show = (next: Area) => {
    setArea(next);
    setElsewhere(false);
    setQuery("");
  };
  const row = (p: Page) => (
    <PhoneNav.Item key={p.id} icon={p.icon} active={page === p.id} mark={p.mark} onClick={() => setPage(p.id)}>
      {p.label}
    </PhoneNav.Item>
  );
  const picture = (i: number, size: 20 | 24) => <Avatar name={projects[i]!.name} color={SWATCHES[i]} kind="org" size={size} decorative />;
  const places = (
    <PhoneNav.Group label="Projects">
      {projects.map((p, i) => (
        <PhoneNav.Item
          key={p.id}
          leading={picture(i, 20)}
          active={elsewhere && i === current}
          onClick={() => {
            setCurrent(i);
            show("project");
          }}
        >
          {p.name}
        </PhoneNav.Item>
      ))}
    </PhoneNav.Group>
  );
  const found = [...project, ...settings].filter((p) => p.label.toLowerCase().includes(query.trim().toLowerCase()));
  return (
    <PhoneNav
      aria-label="Console"
      shows={query ? "found" : `${area}${elsewhere ? " elsewhere" : ""}`}
      said={query ? `${found.length} found` : undefined}
      place={
        area === "project" ? (
          <PhoneNav.Place avatar={picture(current, 24)} description="Switch project" open={elsewhere} onClick={() => setElsewhere((o) => !o)}>
            {projects[current]!.name}
          </PhoneNav.Place>
        ) : area === "home" ? (
          <PhoneNav.Place avatar={<Avatar name={org.name} kind="org" size={24} decorative />}>{org.name}</PhoneNav.Place>
        ) : (
          <PhoneNav.Place avatar={<Avatar name={me.name} size={24} decorative />}>{me.name}</PhoneNav.Place>
        )
      }
      search={<PhoneNav.Search label="Search" value={query} onValueChange={setQuery} />}
      areas={
        <>
          <PhoneNav.Area icon={icons.home} label="Home" active={area === "home"} onClick={() => show("home")} />
          <PhoneNav.Area icon={icons.project} label="Project" active={area === "project"} onClick={() => show("project")} />
          <PhoneNav.Area icon={icons.settings} label="Settings" active={area === "settings"} mark="a new version is ready" onClick={() => show("settings")} />
          <PhoneNav.Area icon={icons.help} label="Help" href="https://docs.kaeso.app" />
        </>
      }
    >
      {query ? (
        found.length ? (
          <PhoneNav.Group label="Pages">
            {found.map((p) => (
              <PhoneNav.Item key={p.id} icon={p.icon} hint={settings.includes(p) ? "Settings" : projects[current]!.name} onClick={() => setPage(p.id)}>
                {p.label}
              </PhoneNav.Item>
            ))}
          </PhoneNav.Group>
        ) : (
          <PhoneNav.Note>Nothing matches. Try another word.</PhoneNav.Note>
        )
      ) : area === "home" ? (
        <>
          <PhoneNav.Group shape="tiles">{home.map(row)}</PhoneNav.Group>
          {places}
        </>
      ) : area === "project" ? (
        elsewhere ? (
          places
        ) : (
          <>
            <PhoneNav.Group shape="tiles">{daily.map(row)}</PhoneNav.Group>
            <PhoneNav.Group label="Gateway" shape="tiles">
              {gateway.map(row)}
            </PhoneNav.Group>
          </>
        )
      ) : elsewhere ? (
        <PhoneNav.Group label="Organizations">
          {organizations.map((name) => (
            <PhoneNav.Item
              key={name}
              leading={<Avatar name={name} kind="org" size={20} decorative />}
              active={name === org.name}
              onClick={() => setElsewhere(false)}
            >
              {name}
            </PhoneNav.Item>
          ))}
        </PhoneNav.Group>
      ) : (
        <>
          <PhoneNav.Group label="Account" shape="tiles">
            {account.map(row)}
          </PhoneNav.Group>
          <PhoneNav.Group
            label={org.name}
            shape="tiles"
            action={
              <Button variant="ghost" size="sm" leadingIcon={icons.swap} aria-label="Switch organization" onClick={() => setElsewhere(true)}>
                Switch
              </Button>
            }
          >
            {organization.map(row)}
          </PhoneNav.Group>
          <PhoneNav.Group shape="tiles">
            <PhoneNav.Item icon={icons.info} active={page === "about"} onClick={() => setPage("about")}>
              About
            </PhoneNav.Item>
            <PhoneNav.Item icon={icons.signOut}>Sign out</PhoneNav.Item>
          </PhoneNav.Group>
        </>
      )}
    </PhoneNav>
  );
}

export const examples = [
  {
    id: "console",
    title: "In the console",
    description: "An area at the foot changes the pages; the project's name leads to the other projects.",
    fn: "Pages",
    minHeight: 640,
  },
];
export const kinds = [
  { name: "Two columns", says: "for pages with short names, so that all of them are in sight", fn: "Columns", wide: true },
  { name: "Rows", says: "for projects and whatever else people name themselves", fn: "Places" },
  { name: "A site's menu", says: "for many pages, in families that fold", fn: "Site" },
  { name: "A site's menu with titles", says: "where the pages have whole phrases for names", fn: "Titles" },
];
export const conditions = [
  { name: "Nothing found", fn: "NothingFound" },
  { name: "Loading", fn: "Loading" },
  { name: "Couldn't load", fn: "Failed" },
];

function Phone({ children }: { children: ReactNode }) {
  return <div className="h-560 w-360 max-w-full overflow-hidden rounded-frame shadow-frame">{children}</div>;
}

const pageNamed = (title: string) => ({ id: title, title, href: "#" });
const pagesOf: SiteNavFamily[] = [
  { id: "start", pages: ["Overview", "Installation", "Theming", "Changelog"].map(pageNamed) },
  { id: "fields", title: "Fields", pages: ["Combobox", "DatePicker", "Input", "ModelPicker", "Select", "Slider", "Textarea"].map(pageNamed) },
  { id: "tables", title: "Rows and tables", pages: ["DataTable", "KeyValue", "List", "Section"].map(pageNamed) },
  { id: "layers", title: "Layers", pages: ["Dialog", "Menu", "Popover", "Sheet", "Tooltip"].map(pageNamed) },
  { id: "messages", title: "Messages", pages: ["Banner", "Empty", "Toast"].map(pageNamed) },
];

export function Site() {
  return (
    <Phone>
      <SiteNav
        aria-label="Documentation"
        brandHref="#"
        search="Find a component"
        families={pagesOf}
        current="Select"
        foot={
          <Button variant="ghost" size="sm" leadingIcon={icons.language}>
            English
          </Button>
        }
      />
    </Phone>
  );
}
export function Titles() {
  return (
    <Phone>
      <SiteNav
        aria-label="Guides"
        pages="titles"
        search="Find a page"
        current="keys"
        families={[
          { id: "start", pages: [pageNamed("Introduction"), { ...pageNamed("Changelog"), external: true }] },
          {
            id: "guides",
            title: "Guides",
            pages: [
              pageNamed("Send your first request"),
              { ...pageNamed("Rotate a provider's key without losing a single request"), id: "keys" },
              { ...pageNamed("Limits per key"), depth: 1 },
            ],
          },
          { id: "api", title: "API", pages: [pageNamed("Errors")] },
        ]}
      />
    </Phone>
  );
}
export function Pages() {
  return (
    <Phone>
      <Console />
    </Phone>
  );
}
export function Columns() {
  return (
    <Phone>
      <Console start="settings" />
    </Phone>
  );
}
export function Places() {
  return (
    <Phone>
      <Console start="home" />
    </Phone>
  );
}
export function NothingFound() {
  return (
    <Phone>
      <Console typed="invoice" />
    </Phone>
  );
}
export function Loading() {
  return (
    <Phone>
      <PhoneNavPending aria-label="Console" />
    </Phone>
  );
}
export function Failed() {
  return (
    <Phone>
      <PhoneNavPending aria-label="Console">The navigation couldn't be loaded. Check your connection, then open it again.</PhoneNavPending>
    </Phone>
  );
}

function Still() {
  return (
    <PhoneNav
      lang="de"
      aria-label="Konsole"
      place={
        <PhoneNav.Place avatar={<Avatar name="Kundenservice" kind="org" size={24} decorative />} description="Projekt wechseln" onClick={() => {}}>
          Kundenservice und Rückfragenbearbeitung
        </PhoneNav.Place>
      }
      search={<PhoneNav.Search label="Suchen" value="" onValueChange={() => {}} />}
      areas={
        <>
          <PhoneNav.Area icon={icons.home} label="Start" />
          <PhoneNav.Area icon={icons.project} label="Projekt" active />
          <PhoneNav.Area icon={icons.settings} label="Einstellungen" mark="eine neue Version ist da" />
          <PhoneNav.Area icon={icons.help} label="Hilfe" href="https://docs.kaeso.app/de" />
        </>
      }
    >
      <PhoneNav.Group shape="tiles">
        <PhoneNav.Item icon={icons.overview}>Übersicht</PhoneNav.Item>
        <PhoneNav.Item icon={icons.requestLog} active>
          Anfrageprotokolle
        </PhoneNav.Item>
        <PhoneNav.Item icon={icons.limit} mark="ein Budget ist zu über 90 % verbraucht">
          Limits
        </PhoneNav.Item>
        <PhoneNav.Item icon={icons.notification}>Benachrichtigungen</PhoneNav.Item>
      </PhoneNav.Group>
      <PhoneNav.Group label="Projekte">
        <PhoneNav.Item leading={<Avatar name="Kundenservice" kind="org" size={20} decorative />}>
          Kundenservice und Rückfragenbearbeitung für alle Standorte
        </PhoneNav.Item>
        <PhoneNav.Item icon={icons.key} hint="Kundenservice und Rückfragenbearbeitung">
          API-Schlüssel
        </PhoneNav.Item>
        <PhoneNav.Item quiet icon={icons.project}>
          Alle 7 Projekte
        </PhoneNav.Item>
        <PhoneNav.Loading rows={2} />
      </PhoneNav.Group>
    </PhoneNav>
  );
}

export function States() {
  return (
    <>
      <StateSection title="A site's pages as titles in one column">
        <Titles />
      </StateSection>
      <StateSection title="Places as rows, long German names, and loading">
        <div className="flex flex-wrap items-start gap-24">
          <Places />
          <Phone>
            <Still />
          </Phone>
          <Columns />
          <Loading />
        </div>
      </StateSection>
    </>
  );
}
