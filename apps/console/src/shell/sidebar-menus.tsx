import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Avatar, Icon, Menu, Text, icons } from "@logicplanes/kaeso-ui";
import { api } from "~/api/client";
import { isApiError } from "~/api/errors";
import { projectQuery } from "~/api/queries/projects";
import { toastApiError } from "~/api/toast-error";
import type { LegalLinksView } from "~/api/generated/types";
import { useMemberships, useSession } from "~/auth/session";
import { t } from "~/i18n";
import { deletionCaption } from "./org-switcher";
import { forgetUserData } from "~/auth/user-data";
import { anyLegalLink } from "./legal-links";
import { docsPage } from "~/format/docs";
import { desktopShell, switchInstance } from "./desktop";
import { useShellParams } from "./params";

// This file loads right after the shell, so the loading page is in before a page is slow enough to need it, and costs the
// first load nothing.
void import("./route-pending").then((m) => m.PagePending.preload()).catch(() => undefined);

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
      <Menu.LinkItem icon={icons.member} href="/settings/account/profile">
        {t("shell.account", "Account")}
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

// On a phone the sidebar that heads a project's pages with its name is closed, so the bar says which project they are in.
export function PhoneProject() {
  const { org, project } = useShellParams();
  return org && project ? <ProjectName org={org} project={project} /> : null;
}

function ProjectName({ org, project }: { org: string; project: string }) {
  const name = useQuery(projectQuery(org, project)).data?.name;
  if (!name) return null;
  return (
    <span className="ml-4 flex max-w-[60%] shrink-0 items-center gap-4">
      <Icon icon={icons.chevronRight} size="xs" className="shrink-0" />
      <Text truncate className="min-w-0">
        {name}
      </Text>
    </span>
  );
}
