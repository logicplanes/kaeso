import { useRouterState } from "@tanstack/react-router";
import { AppFrame, PageHeader } from "@logicplanes/kaeso-ui";
import { pageLabel } from "./page-label";
import { isDrawn, whenDrawn } from "./still";
import { OverviewWaits } from "~/kaeso/today/waiting";
import { t } from "~/i18n";
import { readStored } from "~/storage";

const OVERVIEW = /^\/(orgs\/[^/]+(\/projects\/[^/]+)?\/?)?$/;
const SETTINGS = /^\/settings(\/|$)|\/settings\/?$/;
const TOOLS = /\/projects\/[^/]+\/tools\/?$/;
const LIST =
  /^\/orgs\/[^/]+(\/projects\/[^/]+)?\/(audit-log|evals|keys|limits|logs|mcp-servers|members|models|projects|prompts|providers|service-accounts|sources)\/?$/;

/** What stands under a page's name while it loads: its board, its cards, rows, or nothing where none of them would be right. src/boot.js says the same of a visit's first page. */
export const outlineOf = (path: string): "overview" | "settings" | "list" | "name" =>
  OVERVIEW.test(path) ? "overview" : SETTINGS.test(path) ? "settings" : LIST.test(path) ? "list" : "name";

let shapes: typeof import("./page-shapes") | undefined;
const loadShapes = () => import("./page-shapes").then((m) => void (shapes = m));

/**
 * The outline, once it can be drawn. Rows and cards bring the library's lists along, which a visit's first page doesn't wait for
 * where its own outline has none: they come once that page stands.
 */
export async function ready(path = window.location.pathname): Promise<typeof PagePending> {
  if (isDrawn() || !["overview", "name"].includes(outlineOf(path)) || TOOLS.test(path)) await loadShapes();
  else
    void whenDrawn()
      .then(loadShapes)
      .catch(() => undefined);
  return PagePending;
}

/** `early`: it stands there before the router would show it, so its bars wait until then (styles.css). */
export function PagePending({ early = false }: { early?: boolean }) {
  const bars = early ? { "data-bars-later": "" } : { "data-bars-at-once": "" };
  // Its page's name stands from the start, so only what is under it still arrives.
  const name = useRouterState({ select: (s) => pageLabel(s.location.pathname) });
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const outline = outlineOf(pathname);
  const tools = useRouterState({ select: (s) => TOOLS.test(s.location.pathname) && !(s.location.search as { tab?: string }).tab });
  if (shapes && outline === "settings") return <shapes.SettingsShape name={name} bars={bars} />;
  if (shapes && tools) return <shapes.ToolsShape name={name} bars={bars} />;
  return (
    <>
      <PageHeader start={<AppFrame.MenuButton />} title={name} place={"\u00a0"} />
      {shapes && outline === "list" ? (
        <AppFrame.Body padding="list" {...bars}>
          <shapes.Rows />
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
