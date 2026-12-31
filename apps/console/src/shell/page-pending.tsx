import { useRouterState } from "@tanstack/react-router";
import { AppFrame, List, PageHeader, Skeleton, Toolbar } from "@logicplanes/kaeso-ui";
import { pageLabel } from "./page-label";
import { SettingsLoading } from "./settings-page";
import { OverviewWaits } from "~/kaeso/today/waiting";
import { t } from "~/i18n";
import { readStored } from "~/storage";

const TABS = ["w-40", "w-64", "w-56"];

const OVERVIEW = /^\/(orgs\/[^/]+(\/projects\/[^/]+)?\/?)?$/;
const SETTINGS = /^\/settings(\/|$)|\/settings\/?$/;
const LIST =
  /^\/orgs\/[^/]+(\/projects\/[^/]+)?\/(audit-log|evals|keys|limits|logs|mcp-servers|members|models|projects|prompts|providers|service-accounts|sources)\/?$/;

/** What stands under a page's name while it loads: its board, its cards, rows, or nothing where none of them would be right. src/boot.js says the same of a visit's first page. */
export const outlineOf = (path: string): "overview" | "settings" | "list" | "name" =>
  OVERVIEW.test(path) ? "overview" : SETTINGS.test(path) ? "settings" : LIST.test(path) ? "list" : "name";

/** `early`: it stands there before the router would show it, so its bars wait until then (styles.css). */
export function PagePending({ early = false }: { early?: boolean }) {
  const bars = early ? { "data-bars-later": "" } : { "data-bars-at-once": "" };
  // Its page's name stands from the start, so only what is under it still arrives.
  const name = useRouterState({ select: (s) => pageLabel(s.location.pathname) });
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const outline = outlineOf(pathname);
  // A page that begins with tabs, a search and rows under their places keeps the room for them, so nothing moves down once it is there.
  const tools = useRouterState({ select: (s) => /\/projects\/[^/]+\/tools\/?$/.test(s.location.pathname) && !(s.location.search as { tab?: string }).tab });
  if (outline === "settings")
    return (
      <AppFrame.Settings title={name ?? <Skeleton shape="word" className="w-240 max-w-full" />}>
        <div className="contents" {...bars}>
          <SettingsLoading />
        </div>
      </AppFrame.Settings>
    );
  if (tools)
    return (
      <>
        <PageHeader
          start={<AppFrame.MenuButton />}
          title={name}
          place={"\u00a0"}
          tabs={
            <div className="flex items-center gap-24 ms-12" {...bars}>
              {TABS.map((w) => (
                <Skeleton key={w} shape="line" className={w} />
              ))}
            </div>
          }
        />
        <AppFrame.Body
          padding="list"
          top={
            <Toolbar aria-hidden>
              <div className="contents" {...bars}>
                <Skeleton shape="field" className="w-240 max-sm:flex-1" />
              </div>
            </Toolbar>
          }
          {...bars}
        >
          <List aria-label={t("shell.loading", "Loading")} groups={[]} loading headings={{ title: "" }} ghost={{ marks: true, end: true, subtitle: false }} />
        </AppFrame.Body>
      </>
    );
  return (
    <>
      <PageHeader start={<AppFrame.MenuButton />} title={name} place={"\u00a0"} />
      {outline === "list" ? (
        <AppFrame.Body padding="list" {...bars}>
          <List aria-label={t("shell.loading", "Loading")} items={[]} loading />
        </AppFrame.Body>
      ) : (
        <AppFrame.Body {...bars}>
          <p role="status" className="sr-only">
            {t("shell.loading", "Loading")}
          </p>
          {outline === "overview" && <OverviewWaits under={!pathname.includes("/projects/") && readStored("kaeso:release-banner") !== null} />}
        </AppFrame.Body>
      )}
    </>
  );
}
