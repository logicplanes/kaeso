import { Fragment } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Avatar, Menu, icons, useSidebar, useTheme, type ThemePreference } from "@logicplanes/kaeso-ui";
import { api } from "~/api/client";
import { isApiError } from "~/api/errors";
import { toastApiError } from "~/api/toast-error";
import type { LegalLinksView } from "~/api/generated/types";
import { useMemberships, useSession } from "~/auth/session";
import { t } from "~/i18n";
import { deletionCaption } from "./org-switcher";
import { forgetUserData } from "~/auth/user-data";
import { anyLegalLink } from "./legal-links";
import { docsPage } from "~/format/docs";
import { desktopShell, switchInstance } from "./desktop";

// The dialog's host is among the shell's late listeners, which have loaded by the time a menu opens.
const openFeedback = () => void import("./listeners").then((m) => m.openFeedback());

export function OrgMenu({ org, onCreate }: { org: string; onCreate: () => void }) {
  const session = useSession();
  const memberships = useMemberships();
  const navigate = useNavigate();
  return (
    <>
      {(memberships.length > 1 || session.can_create_orgs) && (
        <>
          <Menu.Group label={t("shell.organizations", "Organizations")}>
            <Menu.RadioGroup value={org} onValueChange={(next) => void navigate({ to: "/orgs/$org", params: { org: next } })}>
              {memberships.map((m) => (
                <Menu.RadioItem
                  key={m.org_id}
                  value={m.org_id}
                  closeOnClick
                  leading={<Avatar name={m.org_name} {...(m.org_avatar_url ? { src: m.org_avatar_url } : {})} kind="org" size={20} decorative />}
                  {...(m.org_state === "scheduled_for_deletion"
                    ? { description: deletionCaption(m.org_deletion_due_at), descriptionTone: "danger" as const }
                    : {})}
                >
                  {m.org_name}
                </Menu.RadioItem>
              ))}
            </Menu.RadioGroup>
            {session.can_create_orgs && (
              <Menu.Item icon={icons.add} onClick={onCreate}>
                {t("shell.createOrg", "Create organization")}
              </Menu.Item>
            )}
          </Menu.Group>
          <Menu.Separator />
        </>
      )}
      <Menu.LinkItem icon={icons.settings} href={`/settings/orgs/${org}/general`}>
        {t("shell.orgSettings", "Organization settings")}
      </Menu.LinkItem>
    </>
  );
}

export function OrgActionsMenu({ org }: { org: string }) {
  const { setCollapsed } = useSidebar();
  const wide = typeof window !== "undefined" && window.matchMedia("(min-width: 1024px)").matches;
  return (
    <>
      <Menu.LinkItem icon={icons.settings} href={`/settings/orgs/${org}/general`}>
        {t("shell.orgSettings", "Organization settings")}
      </Menu.LinkItem>
      {wide && (
        <>
          <Menu.Separator />
          <Menu.Item icon={icons.sidebar} shortcut={["["]} onClick={() => setCollapsed(true, { animate: true })}>
            {t("shell.hideSidebar", "Hide sidebar")}
          </Menu.Item>
        </>
      )}
    </>
  );
}

/** One thing the New button offers: a page or dialog that already creates it, or the page's own create action. */
export interface NewEntry {
  id: string;
  label: string;
  /** The project or organization it is created in, set over its items. */
  group?: string | undefined;
  href?: string | undefined;
  run?: (() => void) | undefined;
  shortcut?: string[] | undefined;
  disabledReason?: string | undefined;
}

export function NewMenu({ entries }: { entries: NewEntry[] }) {
  const item = (e: NewEntry) =>
    e.href ? (
      <Menu.LinkItem key={e.id} icon={icons.add} href={e.href}>
        {e.label}
      </Menu.LinkItem>
    ) : (
      <Menu.Item
        key={e.id}
        icon={icons.add}
        {...(e.run ? { onClick: e.run } : {})}
        {...(e.shortcut ? { shortcut: e.shortcut } : {})}
        {...(e.disabledReason ? { disabled: true, description: e.disabledReason } : {})}
      >
        {e.label}
      </Menu.Item>
    );
  const page = entries.filter((e) => e.id === "page");
  const groups = [...new Set(entries.flatMap((e) => (e.group ? [e.group] : [])))];
  const rest = entries.filter((e) => e.id !== "page" && !e.group);
  const sections = [
    ...(page.length ? [page.map(item)] : []),
    ...groups.map((g) => (
      <Menu.Group key={g} label={g}>
        {entries.filter((e) => e.group === g).map(item)}
      </Menu.Group>
    )),
    ...(rest.length ? [rest.map(item)] : []),
  ];
  return (
    <>
      {sections.map((section, i) => (
        <Fragment key={i}>
          {i > 0 && <Menu.Separator />}
          {section}
        </Fragment>
      ))}
    </>
  );
}

export function AccountMenu({ onCreate }: { onCreate: () => void }) {
  const session = useSession();
  const memberships = useMemberships();
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const signOut = async () => {
    try {
      await api.POST("/platform/v1/auth/logout");
    } catch (e) {
      if (!(isApiError(e) && e.status === 401)) {
        toastApiError(e);
        return;
      }
    }
    queryClient.clear();
    forgetUserData();
    await navigate({ to: "/sign-in", search: { done: "signed-out" } });
  };

  return (
    <>
      <Menu.LinkItem icon={icons.settings} href="/settings/account/profile">
        {t("shell.accountSettings", "Account settings")}
      </Menu.LinkItem>
      {session.user.is_instance_admin && (
        <Menu.LinkItem icon={icons.instance} href="/settings/instance/general">
          {t("shell.instance", "Instance")}
        </Menu.LinkItem>
      )}
      {memberships.length === 0 && session.can_create_orgs && (
        <Menu.Item icon={icons.add} onClick={onCreate}>
          {t("shell.createOrg", "Create organization")}
        </Menu.Item>
      )}
      {session.feedback && (
        <Menu.Item icon={icons.mail} onClick={openFeedback}>
          {t("shell.feedback", "Send feedback")}
        </Menu.Item>
      )}
      {session.demo && (
        <Menu.LinkItem icon={icons.download} href={docsPage("/self-hosting/installation")} external>
          {t("shell.installKaeso", "Install Kaeso")}
        </Menu.LinkItem>
      )}
      <Menu.Separator />
      <ThemeItems />
      <LegalMenuItems legal={session.legal} />
      <Menu.Separator />
      {desktopShell() && (
        <Menu.Item icon={icons.swap} onClick={switchInstance}>
          {t("shell.switchInstance", "Switch")}
        </Menu.Item>
      )}
      <Menu.Item icon={icons.signOut} onClick={() => void signOut()}>
        {t("shell.signOut", "Sign out")}
      </Menu.Item>
    </>
  );
}

function ThemeItems() {
  const { theme, setTheme } = useTheme();
  return (
    <Menu.Group label={t("shell.theme", "Theme")}>
      <Menu.RadioGroup value={theme} onValueChange={(v) => setTheme(v as ThemePreference)}>
        <Menu.RadioItem value="system" icon={icons.themeSystem}>
          {t("shell.theme.system", "System")}
        </Menu.RadioItem>
        <Menu.RadioItem value="light" icon={icons.themeLight}>
          {t("shell.theme.light", "Light")}
        </Menu.RadioItem>
        <Menu.RadioItem value="dark" icon={icons.themeDark}>
          {t("shell.theme.dark", "Dark")}
        </Menu.RadioItem>
      </Menu.RadioGroup>
    </Menu.Group>
  );
}

function LegalMenuItems({ legal }: { legal: LegalLinksView }) {
  if (!anyLegalLink(legal)) return null;
  return (
    <>
      <Menu.Separator />
      {legal.imprint_url && (
        <Menu.LinkItem icon={icons.legal} href={legal.imprint_url} external>
          {t("shell.legal.imprint", "Legal notice")}
        </Menu.LinkItem>
      )}
      {legal.privacy_url && (
        <Menu.LinkItem icon={icons.security} href={legal.privacy_url} external>
          {t("shell.legal.privacy", "Privacy")}
        </Menu.LinkItem>
      )}
    </>
  );
}
