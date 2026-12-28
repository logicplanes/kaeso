import { useMemo } from "react";
import { useLocation } from "@tanstack/react-router";
import { useMemberships, useOrgRights, useSession } from "~/auth/session";
import { t } from "~/i18n";
import { readStoredJson } from "~/storage";
import { AREAS_KEY } from "./areas";
import { ABOUT_PAGES, INSTANCE_PAGES, ORG_SETTINGS_PAGES, accountPages, type SettingsPage } from "./settings-pages";

export interface SettingsGroup {
  id: "account" | "org" | "instance" | "about";
  /** Whose settings these are; About is nobody's. */
  owner: string | undefined;
  base: string;
  pages: SettingsPage[];
}

export const settingsPath = (group: SettingsGroup, page: SettingsPage) => `${group.base}/${page.path}`;

/** Whether the page at `pathname` is the one at `href`, or opened from it, such as one agent from Agents. */
export const isUnder = (pathname: string, href: string) => pathname === href || pathname.startsWith(`${href}/`);

/** All settings this person may open, by whose they are, in the one order every list of them has. */
export function useSettingsGroups(org: string | undefined): SettingsGroup[] {
  const admin = useSession().user.is_instance_admin;
  const rights = useOrgRights(org ?? "");
  const name = useMemberships().find((m) => m.org_id === org)?.org_name;
  return useMemo(() => {
    const groups: SettingsGroup[] = [
      { id: "account", owner: t("shell.account", "Account"), base: "/settings/account", pages: accountPages() },
      {
        id: "org",
        owner: name ?? t("common.organization", "Organization"),
        base: `/settings/orgs/${org}`,
        pages: org ? ORG_SETTINGS_PAGES.filter((p) => !p.right || rights.has(p.right)) : [],
      },
      { id: "instance", owner: t("shell.instance", "Instance"), base: "/settings/instance", pages: admin ? INSTANCE_PAGES : [] },
      { id: "about", owner: undefined, base: "/settings", pages: ABOUT_PAGES },
    ];
    return groups.filter((g) => g.pages.length);
  }, [org, name, rights, admin]);
}

/** Names a settings page without its organization, which may be another one the next time: `org/members`, `account/profile`. */
export function settingsPageAt(groups: SettingsGroup[], pathname: string): string | undefined {
  for (const g of groups) for (const p of g.pages) if (isUnder(pathname, settingsPath(g, p))) return `${g.id}/${p.path}`;
  return undefined;
}

export const FIRST_SETTINGS = "/settings/account/profile";

/** Where Settings opens: the page of them one was on last, if one may still open it, or the profile. */
export function lastSettings(groups: SettingsGroup[], pathname: string): string {
  const last = settingsPageAt(groups, pathname) ?? (readStoredJson(AREAS_KEY) as { settings?: unknown } | null)?.settings;
  for (const g of groups) for (const p of g.pages) if (`${g.id}/${p.path}` === last) return settingsPath(g, p);
  return FIRST_SETTINGS;
}

export function useLastSettings(org: string | undefined): string {
  const pathname = useLocation({ select: (l) => l.pathname });
  return lastSettings(useSettingsGroups(org), pathname);
}
