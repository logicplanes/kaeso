import { useRef, useState, type ReactNode, type SyntheticEvent } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useLocation, useNavigate } from "@tanstack/react-router";
import { Badge, Sidebar, Text } from "@logicplanes/kaeso-ui";
import { updatesQuery } from "~/api/queries/instance";
import { prefetchSettingsLink } from "~/api/queries/settings-prefetch";
import { waitsForAdmin } from "~/features/instance/update-status";
import { useMemberships, useOrgRights, useSession } from "~/auth/session";
import { t } from "~/i18n";
import { readLast } from "./last";
import { BackToApp } from "./app-sidebar";
import { ABOUT_PAGES, INSTANCE_PAGES, ORG_SETTINGS_PAGES, accountPages, type SettingsPage } from "./settings-pages";
import { useShellParams } from "./params";
import { useRevealCurrent } from "./reveal-current";

export function SettingsSidebar() {
  const rows = useRef<HTMLDivElement>(null);
  useRevealCurrent(rows);
  const params = useShellParams();
  const session = useSession();
  const memberships = useMemberships();
  const last = readLast();
  const org = params.org ?? last?.org ?? memberships[0]?.org_id ?? "";
  const orgName = session.memberships.find((m) => m.org_id === org)?.org_name ?? t("common.organization", "Organization");
  const orgRights = useOrgRights(org);
  const [query, setQuery] = useState("");
  const pathname = useLocation({ select: (l) => l.pathname });
  const updates = useQuery({ ...updatesQuery, enabled: session.can_administer_instance });
  const trailing = (p: SettingsPage) =>
    p.id === "updates" && updates.data && waitsForAdmin(updates.data) ? <Badge tone="info">{t("shell.settings.updateNew", "New")}</Badge> : undefined;
  const match = (p: SettingsPage) => !query.trim() || p.label().toLowerCase().includes(query.trim().toLowerCase());
  const ownPages = accountPages();
  const orgPages = org ? ORG_SETTINGS_PAGES.filter((p) => !p.right || orgRights.has(p.right)) : [];
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const prefetch = (e: SyntheticEvent) => {
    const href = (e.target as Element).closest("a")?.getAttribute("href");
    if (href) prefetchSettingsLink(queryClient, href);
  };
  const matches = [
    ...ownPages.filter(match).map((p) => `/settings/account/${p.path}`),
    ...orgPages.filter(match).map((p) => `/settings/orgs/${org}/${p.path}`),
    ...(session.user.is_instance_admin ? INSTANCE_PAGES.filter(match).map((p) => `/settings/instance/${p.path}`) : []),
    ...ABOUT_PAGES.filter(match).map((p) => `/settings/${p.path}`),
  ];
  const anyMatch = matches.length > 0;
  const group = (label: string | undefined, base: string, pages: SettingsPage[], extra?: (p: SettingsPage) => ReactNode) => {
    const shown = pages.filter(match);
    if (!shown.length) return null;
    return (
      <Sidebar.Group label={label} collapsible={false}>
        {shown.map((p) => (
          <Sidebar.Item
            key={p.id}
            icon={p.icon}
            href={`${base}/${p.path}`}
            active={pathname === `${base}/${p.path}` || pathname.startsWith(`${base}/${p.path}/`)}
            trailing={extra?.(p)}
          >
            {p.label()}
          </Sidebar.Item>
        ))}
      </Sidebar.Group>
    );
  };
  return (
    <Sidebar aria-label={t("common.settings", "Settings")}>
      <Sidebar.Brand lead={<BackToApp org={org} />}>
        <Sidebar.CollapseToggle />
      </Sidebar.Brand>
      <Sidebar.Filter
        label={t("shell.searchSettings", "Search settings")}
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onClear={() => setQuery("")}
        onKeyDown={(e) => e.key === "Enter" && query.trim() && matches[0] && void navigate({ href: matches[0] })}
      />
      <Sidebar.Content ref={rows} onPointerOver={prefetch} onFocus={prefetch}>
        {group(t("shell.account", "Account"), "/settings/account", ownPages)}
        {org && group(orgName, `/settings/orgs/${org}`, orgPages)}
        {session.user.is_instance_admin && group(t("shell.instance", "Instance"), "/settings/instance", INSTANCE_PAGES, trailing)}
        {group(undefined, "/settings", ABOUT_PAGES)}
        {query.trim() && !anyMatch && (
          <Text variant="small" tone="secondary" className="mx-12">
            {t("shell.noSettingsMatch", "No settings match")}
          </Text>
        )}
      </Sidebar.Content>
    </Sidebar>
  );
}
