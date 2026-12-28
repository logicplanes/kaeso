import { t } from "~/i18n";
import { ORG_AREA_PAGES, PROJECT_PAGES } from "./pages";
import { ABOUT_PAGES, ACCOUNT_PAGES, INSTANCE_PAGES, ORG_SETTINGS_PAGES } from "./settings-pages";

interface NavigationPage {
  path: string;
  label: () => string;
}

const pageOf = (pages: NavigationPage[], segment: string) => pages.find((page) => page.path === segment);

function navigationPage(pathname: string): NavigationPage | undefined {
  const [area, id, section, inside, page] = pathname.split("/").filter(Boolean);
  if (area === "orgs" && id) {
    if (section === "projects" && inside) return pageOf(PROJECT_PAGES, page ?? "");
    return pageOf(ORG_AREA_PAGES, section ?? "");
  }
  if (area !== "settings") return undefined;
  if (id === "account") return pageOf(ACCOUNT_PAGES, section ?? "profile");
  if (id === "instance") return pageOf(INSTANCE_PAGES, section ?? "general");
  if (id === "orgs" && section) return pageOf(ORG_SETTINGS_PAGES, inside ?? "general");
  if (id === "about") return pageOf(ABOUT_PAGES, "about");
  return undefined;
}

/** Whose settings the page at `pathname` belongs to, as far as its address says; an organization's name comes with the page and has its room until then. */
export function settingsOwner(pathname: string): string | undefined {
  const [, area, id] = pathname.split("/");
  if (area !== "settings") return undefined;
  return id === "account" ? t("shell.account", "Account") : id === "instance" ? t("shell.instance", "Instance") : id === "orgs" ? "\u00a0" : undefined;
}

/** The navigation's name for the page at `pathname` in the current language; none outside the navigation's pages. */
export function pageLabel(pathname: string): string | undefined {
  return navigationPage(pathname)?.label();
}
