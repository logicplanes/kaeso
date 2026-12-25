import { useState, type ReactNode, type SyntheticEvent } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useLocation, useNavigate } from "@tanstack/react-router";
import { AppSidebar, AppSidebarFilter, Badge } from "@logicplanes/kaeso-ui";
import { updatesQuery } from "~/api/queries/instance";
import { prefetchSettingsLink } from "~/api/queries/settings-prefetch";
import { waitsForAdmin } from "~/features/instance/update-status";
import { useMemberships, useOrgRights, useSession } from "~/auth/session";
import { t } from "~/i18n";
import type { Area } from "./areas";
import { readLast } from "./last";
import { ABOUT_PAGES, INSTANCE_PAGES, ORG_SETTINGS_PAGES, accountPages, type SettingsPage } from "./settings-pages";
import { useShellParams } from "./params";

interface Group {
  area: Area;
  base: string;
  /** Whose pages these are: a heading, or the panel's title over the first ones. */
  owner: string | undefined;
  label?: string;
  pages: SettingsPage[];
}

// What people open most in an organization's settings, above the rest.
const FIRST = new Set(["members", "limits", "audit-log"]);

/** The settings of the organization and the instance, or the person's account. A search finds a page in all of them. */
export function SettingsPanel({ area }: { area: Area }) {
  const params = useShellParams();
  const session = useSession();
  const memberships = useMemberships();
  const org = params.org ?? readLast()?.org ?? memberships[0]?.org_id ?? "";
  const orgRights = useOrgRights(org);
  const [query, setQuery] = useState("");
  const pathname = useLocation({ select: (l) => l.pathname });
  const updates = useQuery({ ...updatesQuery, enabled: session.can_administer_instance });
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const words = query.trim().toLowerCase();
  const orgName = org ? (session.memberships.find((m) => m.org_id === org)?.org_name ?? t("common.organization", "Organization")) : undefined;
  const orgPages = org ? ORG_SETTINGS_PAGES.filter((p) => !p.right || orgRights.has(p.right)) : [];
  const orgBase = `/settings/orgs/${org}`;
  const instance = t("shell.instance", "Instance");
  const account = t("shell.account", "Account");
  // A search lists each owner's pages once, under one heading.
  const all: Group[] = [
    ...(words
      ? [{ area: "settings" as const, base: orgBase, owner: orgName, pages: orgPages }]
      : [
          { area: "settings" as const, base: orgBase, owner: orgName, pages: orgPages.filter((p) => FIRST.has(p.id)) },
          {
            area: "settings" as const,
            base: orgBase,
            owner: orgName,
            label: t("common.settings", "Settings"),
            pages: orgPages.filter((p) => !FIRST.has(p.id)),
          },
        ]),
    { area: "settings", base: "/settings/instance", owner: instance, label: instance, pages: session.user.is_instance_admin ? INSTANCE_PAGES : [] },
    { area: "account", base: "/settings/account", owner: account, pages: accountPages() },
    { area: "account", base: "/settings", owner: undefined, pages: ABOUT_PAGES },
  ];
  const title = area === "account" ? account : orgPages.length ? orgName : instance;
  const groups = all
    .filter((g) => words || g.area === area)
    .map((g) => ({ ...g, pages: g.pages.filter((p) => p.label().toLowerCase().includes(words)) }))
    .filter((g) => g.pages.length);
  const first = groups[0]?.pages[0] && `${groups[0].base}/${groups[0].pages[0].path}`;
  const trailing = (p: SettingsPage): ReactNode =>
    p.id === "updates" && updates.data && waitsForAdmin(updates.data) ? <Badge tone="info">{t("shell.settings.updateNew", "New")}</Badge> : undefined;
  const prefetch = (e: SyntheticEvent) => {
    const href = (e.target as Element).closest("a")?.getAttribute("href");
    if (href) prefetchSettingsLink(queryClient, href);
  };
  return (
    <>
      <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{title}</AppSidebar.Title>
      <AppSidebarFilter
        label={t("shell.searchSettings", "Search settings")}
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onClear={() => setQuery("")}
        onKeyDown={(e) => e.key === "Enter" && words && first && void navigate({ href: first })}
      />
      <AppSidebar.Content onPointerOver={prefetch} onFocus={prefetch}>
        {groups.map((g) => (
          <AppSidebar.Section key={`${g.base} ${g.label ?? ""}`} label={words ? g.owner : g.label === title ? undefined : g.label}>
            {g.pages.map((p) => {
              const href = `${g.base}/${p.path}`;
              return (
                <AppSidebar.Item key={p.id} icon={p.icon} href={href} active={pathname === href || pathname.startsWith(`${href}/`)} trailing={trailing(p)}>
                  {p.label()}
                </AppSidebar.Item>
              );
            })}
          </AppSidebar.Section>
        ))}
        {words && !groups.length && (
          <AppSidebar.Section>
            <AppSidebar.Note>{t("shell.noSettingsMatch", "No settings match")}</AppSidebar.Note>
          </AppSidebar.Section>
        )}
      </AppSidebar.Content>
    </>
  );
}
