import type { IconData } from "@logicplanes/kaeso-ui";
import { ORG_ADMINISTRATION_PAGES, ORG_AREA_PAGES, PROJECT_PAGES } from "./pages";
import { ABOUT_PAGES, ACCOUNT_PAGES, INSTANCE_PAGES, ORG_SETTINGS_PAGES } from "./settings-pages";

interface NavigationPage {
  path: string;
  icon: IconData;
  label: () => string;
}

const pageOf = (pages: NavigationPage[], segment: string) => pages.find((page) => page.path === segment);

function navigationPage(pathname: string): NavigationPage | undefined {
  const [area, id, section, inside, page] = pathname.split("/").filter(Boolean);
  if (area === "orgs" && id) {
    if (section === "projects" && inside) return pageOf(PROJECT_PAGES, page ?? "");
    return pageOf([...ORG_AREA_PAGES, ...ORG_ADMINISTRATION_PAGES], section ?? "");
  }
  if (area !== "settings") return undefined;
  if (id === "account") return pageOf(ACCOUNT_PAGES, section ?? "profile");
  if (id === "instance") return pageOf(INSTANCE_PAGES, section ?? "general");
  if (id === "orgs" && section) return pageOf(ORG_SETTINGS_PAGES, inside ?? "general");
  if (id === "about") return pageOf(ABOUT_PAGES, "about");
  return undefined;
}

/** The icon the navigation shows beside the page at `pathname`, for the app's tab; none outside the navigation's pages. */
export function pageIcon(pathname: string): IconData | undefined {
  return navigationPage(pathname)?.icon;
}

/** The navigation's name for the page at `pathname` in the current language; none outside the navigation's pages. */
export function pageLabel(pathname: string): string | undefined {
  return navigationPage(pathname)?.label();
}
