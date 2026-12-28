import { useState } from "react";
import { Avatar, Button, PhoneNav, PhoneNavPending, SiteNav, icons, type IconData, type SiteNavFamily } from "@logicplanes/kaeso-ui";
import { members, org, projects } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Phone navigation",
  description:
    "An app's navigation on a phone, filling the screen: where one is, a search field, the pages of an area and, in the thumb's reach, the areas. The console uses it.",
  group: "Frame",
  entry: "phone-nav",
  import: "PhoneNav, PhoneNavPending, SiteNav",
  keyboard: [["Escape", "Empties the search field, then closes the menu"]],
  a11y: [
    "The page one is on has aria-current=page; the area shown has aria-pressed.",
    "Every area keeps its name for screen readers where only its picture fits.",
    "Rows, tiles and areas are at least 44px high, the pages of a site 40px.",
  ],
};

type Page = { id: string; label: string; icon: IconData; mark?: string };
const daily: Page[] = [
  { id: "overview", label: "Overview", icon: icons.overview },
  { id: "playground", label: "Playground", icon: icons.playground },
  { id: "analytics", label: "Analytics", icon: icons.usage },
  { id: "logs", label: "Request logs", icon: icons.requestLog },
];
const gateway: Page[] = [
  { id: "keys", label: "API keys", icon: icons.key },
  { id: "models", label: "Models", icon: icons.model },
  { id: "limits", label: "Limits", icon: icons.limit, mark: "a budget is over 90% used" },
];
const account: Page[] = [
  { id: "profile", label: "Profile", icon: icons.member },
  { id: "appearance", label: "Appearance", icon: icons.themeSystem },
];
const organization: Page[] = [
  { id: "general", label: "General", icon: icons.settings },
  { id: "members", label: "Members", icon: icons.members },
  { id: "audit-log", label: "Audit log", icon: icons.audit },
];
const settings = [...account, ...organization];

type Area = "home" | "project" | "settings";

function Console({ start = "project", german = false }: { start?: Area; german?: boolean }) {
  const [area, setArea] = useState<Area>(start);
  const [page, setPage] = useState("logs");
  const [project, setProject] = useState(projects[0]!.id);
  const [places, setPlaces] = useState(false);
  const [query, setQuery] = useState("");
  const me = members[0]!;
  const current = projects.find((p) => p.id === project)!;
  const show = (next: Area) => {
    setArea(next);
    setPlaces(false);
    setQuery("");
  };
  const row = (p: Page) => (
    <PhoneNav.Item key={p.id} icon={p.icon} active={page === p.id} mark={p.mark} onClick={() => setPage(p.id)}>
      {p.label}
    </PhoneNav.Item>
  );
  const switchTo = projects.map((p) => (
    <PhoneNav.Item
      key={p.id}
      leading={<Avatar name={p.name} kind="org" size={20} decorative />}
      active={places && p.id === project}
      onClick={() => {
        setProject(p.id);
        show("project");
      }}
    >
      {p.name}
    </PhoneNav.Item>
  ));
  const found = query ? [...daily, ...gateway, ...settings].filter((p) => p.label.toLowerCase().includes(query.trim().toLowerCase())) : [];
  return (
    <PhoneNav
      aria-label="Console"
      shows={query ? "found" : places ? "places" : area}
      said={query ? `${found.length} found` : undefined}
      place={
        area === "project" ? (
          <PhoneNav.Place
            avatar={<Avatar name={current.name} kind="org" size={24} decorative />}
            description="Switch project"
            open={places}
            onClick={() => setPlaces((o) => !o)}
          >
            {german ? "Kundenservice und Rückfragenbearbeitung" : current.name}
          </PhoneNav.Place>
        ) : (
          <PhoneNav.Place
            avatar={area === "settings" ? <Avatar name={me.name} size={24} decorative /> : <Avatar name={org.name} kind="org" size={24} decorative />}
          >
            {area === "settings" ? me.name : org.name}
          </PhoneNav.Place>
        )
      }
      search={<PhoneNav.Search label={german ? "Suchen" : "Search"} value={query} onValueChange={setQuery} />}
      areas={
        <>
          <PhoneNav.Area icon={icons.home} label={german ? "Start" : "Home"} active={area === "home"} onClick={() => show("home")} />
          <PhoneNav.Area icon={icons.project} label={german ? "Projekt" : "Project"} active={area === "project"} onClick={() => show("project")} />
          <PhoneNav.Area
            icon={icons.settings}
            label={german ? "Einstellungen" : "Settings"}
            active={area === "settings"}
            mark="a new version is ready"
            onClick={() => show("settings")}
          />
          <PhoneNav.Area icon={icons.help} label={german ? "Hilfe" : "Help"} href="https://docs.kaeso.app" />
        </>
      }
    >
      {query ? (
        found.length ? (
          <PhoneNav.Group>
            {found.map((p) => (
              <PhoneNav.Item key={p.id} icon={p.icon} hint={settings.includes(p) ? "Settings" : current.name} onClick={() => setPage(p.id)}>
                {p.label}
              </PhoneNav.Item>
            ))}
          </PhoneNav.Group>
        ) : (
          <PhoneNav.Note>Nothing matches</PhoneNav.Note>
        )
      ) : places || area === "home" ? (
        <PhoneNav.Group label="Projects">{switchTo}</PhoneNav.Group>
      ) : area === "project" ? (
        <>
          <PhoneNav.Group shape="tiles">{daily.map(row)}</PhoneNav.Group>
          <PhoneNav.Group label="Gateway" shape="tiles">
            {gateway.map(row)}
          </PhoneNav.Group>
        </>
      ) : (
        <>
          <PhoneNav.Group label="Account" shape="tiles">
            {account.map(row)}
          </PhoneNav.Group>
          <PhoneNav.Group label={org.name} shape="tiles">
            {organization.map(row)}
          </PhoneNav.Group>
          <PhoneNav.Group shape="tiles">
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
    description:
      "Choose an area at the foot: its pages take the list's place. The project's name leads to the other projects. `AppFrame` with `phoneScreen` opens it from the page's own menu button on a phone.",
    fn: "Pages",
    minHeight: 640,
  },
  {
    id: "site",
    title: "On a site with many pages",
    description:
      "The families fold, with the one of the current page open, and the field finds a page by its name in place. This site and the documentation use it.",
    fn: "Site",
    minHeight: 640,
  },
];

const pageNamed = (title: string) => ({ id: title, title, href: "#" });
const pagesOf: SiteNavFamily[] = [
  { id: "start", pages: ["Overview", "Installation", "Theming", "Changelog"].map(pageNamed) },
  { id: "fields", title: "Fields", pages: ["Combobox", "DatePicker", "Input", "ModelPicker", "Select", "Slider", "Textarea"].map(pageNamed) },
  { id: "tables", title: "Rows and tables", pages: ["DataTable", "KeyValue", "List", "Pagination"].map(pageNamed) },
  { id: "layers", title: "Layers", pages: ["Dialog", "Menu", "Popover", "Sheet", "Tooltip"].map(pageNamed) },
  { id: "messages", title: "Messages", pages: ["Banner", "Empty", "Toast"].map(pageNamed) },
];

export function Site() {
  return (
    <div className="h-560 w-360 max-w-full overflow-hidden rounded-frame shadow-frame">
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
    </div>
  );
}

export function Pages() {
  return (
    <div className="h-560 w-360 max-w-full overflow-hidden rounded-frame shadow-frame">
      <Console />
    </div>
  );
}

export function States() {
  return (
    <>
      <StateSection title="A site's pages as titles in one column">
        <div className="h-560 w-320 overflow-hidden rounded-frame shadow-frame">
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
        </div>
      </StateSection>
      <StateSection title="Places as rows, long German names, and loading">
        <div className="flex flex-wrap items-start gap-24">
          <div className="h-560 w-320 overflow-hidden rounded-frame shadow-frame">
            <Console start="home" />
          </div>
          <div className="h-560 w-320 overflow-hidden rounded-frame shadow-frame">
            <Console german />
          </div>
          <div className="h-560 w-320 overflow-hidden rounded-frame shadow-frame">
            <PhoneNavPending aria-label="Console" />
          </div>
        </div>
      </StateSection>
    </>
  );
}
