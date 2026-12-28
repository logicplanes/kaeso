import { useEffect } from "react";
import { AppSidebar, Avatar } from "@logicplanes/kaeso-ui";
import { useSession } from "~/auth/session";
import { locale, t } from "~/i18n";
import { dateFormatter } from "@logicplanes/kaeso-ui/format";
import { inZone, yearOf } from "~/format/zone";
import { preloadPictures } from "./pictures";
import { OpensWhenReady, useSidebarMenus } from "./sidebar-menus-load";
import { openCreateOrg } from "./create-org-host";

export function deletionCaption(iso: string | null | undefined, now = new Date()): string {
  if (!iso) return t("shell.deletion.scheduled", "Scheduled for deletion");
  const day = new Date(iso);
  const date = dateFormatter({ day: "numeric", month: "short", ...inZone(), ...(yearOf(day) === yearOf(now) ? {} : { year: "numeric" }) }, locale())(day);
  return t("shell.deletion.on", "Deletion on {day}", { day: date });
}

/** The organization and its menu, a picture in the rail. */
export function OrgSwitcher({ org }: { org: string }) {
  const session = useSession();
  const current = session.memberships.find((m) => m.org_id === org);
  const name = current?.org_name ?? t("common.organization", "Organization");
  const caption = current?.org_state === "scheduled_for_deletion" ? deletionCaption(current.org_deletion_due_at) : null;
  const menus = useSidebarMenus();
  useEffect(() => preloadPictures(session.memberships.map((m) => m.org_avatar_url)), [session.memberships]);

  // With one organization and no right to create another there is nothing to choose.
  const switches = session.memberships.length > 1 || session.can_create_orgs;
  return (
    <OpensWhenReady ready={!!menus}>
      <AppSidebar.RailSwitcher
        avatar={<Avatar name={name} {...(current?.org_avatar_url ? { src: current.org_avatar_url } : {})} kind="org" size={24} decorative />}
        label={name}
        {...(caption ? { caption, captionTone: "danger" as const } : {})}
        aria-label={
          session.can_create_orgs ? t("shell.orgSwitcher.description", "Switch or create an organization") : t("shell.palette.switchOrg", "Switch organization")
        }
        switches
      >
        {switches ? menus ? <menus.OrgMenu org={org} onCreate={openCreateOrg} /> : null : undefined}
      </AppSidebar.RailSwitcher>
    </OpensWhenReady>
  );
}

export function AccountSwitcher({ org }: { org: string | undefined }) {
  const session = useSession();
  const picture = session.user.avatar_url ? { src: session.user.avatar_url } : {};
  const menus = useSidebarMenus();
  useEffect(() => preloadPictures([session.user.avatar_url]), [session.user.avatar_url]);

  return (
    <OpensWhenReady ready={!!menus}>
      <AppSidebar.RailSwitcher
        at="bottom"
        avatar={<Avatar name={session.user.name} {...picture} size={24} decorative />}
        label={session.user.name}
        aria-label={t("shell.orgSwitcher.personDescription", "Settings and sign out")}
        header={menus && <menus.AccountHead />}
      >
        {menus ? <menus.AccountMenu org={org} onCreate={openCreateOrg} /> : null}
      </AppSidebar.RailSwitcher>
    </OpensWhenReady>
  );
}
