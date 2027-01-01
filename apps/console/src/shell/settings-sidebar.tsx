import { useLayoutEffect, useRef, useState, type ReactNode, type SyntheticEvent } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useLocation, useNavigate } from "@tanstack/react-router";
import { AppSidebar, AppSidebarFilter, Badge } from "@logicplanes/kaeso-ui";
import { updatesQuery } from "~/api/queries/instance";
import { prefetchSettingsLink } from "~/api/queries/settings-prefetch";
import { waitsForAdmin } from "~/features/instance/update-status";
import { useMemberships, useSession } from "~/auth/session";
import { t } from "~/i18n";
import { useDesktopInstall } from "./desktop";
import { readLast } from "./last";
import { isUnder, lastSettings, settingsPath, useSettingsGroups, type SettingsGroup } from "./settings-groups";
import type { SettingsPage } from "./settings-pages";
import { useShellParams } from "./params";

/** Every word stands in the page's name or its owner's, so "instance updates" finds the one and "instance" all of them; Chinese writes both as one word. */
const matches = (query: string[], group: SettingsGroup, page: SettingsPage) => {
  const [name, owner] = [page.label(), group.owner ?? ""];
  const own = `${name} ${owner} ${owner}${name}`.toLowerCase();
  return query.every((word) => own.includes(word));
};

/** The person's settings, the organization's and the instance's in one list. */
export function SettingsPanel() {
  const params = useShellParams();
  const session = useSession();
  const app = useDesktopInstall();
  const memberships = useMemberships();
  const all = useSettingsGroups(params.org ?? readLast()?.org ?? memberships[0]?.org_id);
  const [query, setQuery] = useState("");
  const pathname = useLocation({ select: (l) => l.pathname });
  const list = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = list.current;
    // Shown while the pointer rests on Settings, it stands already where the press will lead.
    const row = el?.querySelector("[aria-current=page]") ? undefined : el?.querySelector(`a[href="${lastSettings(all, pathname)}"]`);
    if (!el || !row) return;
    const [box, own] = [el.getBoundingClientRect(), row.getBoundingClientRect()];
    if (own.bottom + own.height > box.bottom) el.scrollTop = own.top - box.top - (box.height - own.height) / 2;
    // Only as it is brought up: from then on it is the person's to scroll.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const updates = useQuery({ ...updatesQuery, enabled: session.can_administer_instance });
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const words = query.trim().toLowerCase();
  const groups = all.map((g) => ({ ...g, pages: g.pages.filter((p) => matches(words.split(/\s+/), g, p)) })).filter((g) => g.pages.length);
  const open = () => {
    const found = groups.flatMap((g) => g.pages.map((p) => ({ href: settingsPath(g, p), name: p.label().toLowerCase() })));
    const best = found.find((f) => f.name === words) ?? found[0];
    if (words && best) void navigate({ href: best.href });
  };
  const trailing = (p: SettingsPage): ReactNode =>
    p.id === "updates" && updates.data && waitsForAdmin(updates.data, app) ? <Badge tone="info">{t("shell.settings.updateNew", "New")}</Badge> : undefined;
  const prefetch = (e: SyntheticEvent) => {
    const href = (e.target as Element).closest("a")?.getAttribute("href");
    if (href) prefetchSettingsLink(queryClient, href);
  };
  return (
    <>
      <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{t("common.settings", "Settings")}</AppSidebar.Title>
      <AppSidebarFilter
        label={t("shell.searchSettings", "Search settings")}
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        onClear={() => setQuery("")}
        onKeyDown={(e) => e.key === "Enter" && open()}
      />
      <AppSidebar.Content ref={list} onPointerOver={prefetch} onFocus={prefetch}>
        {groups.map((g) => (
          <AppSidebar.Section key={g.id} label={g.owner}>
            {g.pages.map((p) => {
              const href = settingsPath(g, p);
              return (
                <AppSidebar.Item key={p.id} icon={p.icon} href={href} active={isUnder(pathname, href)} trailing={trailing(p)}>
                  {p.label()}
                </AppSidebar.Item>
              );
            })}
          </AppSidebar.Section>
        ))}
        {!groups.length && (
          <AppSidebar.Section>
            <AppSidebar.Note>{t("shell.noSettingsMatch", "No settings match")}</AppSidebar.Note>
          </AppSidebar.Section>
        )}
      </AppSidebar.Content>
    </>
  );
}
