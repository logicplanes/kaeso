import { useQueryClient } from "@tanstack/react-query";
import { useLocation, useNavigate } from "@tanstack/react-router";
import { Avatar, Menu, icons } from "@logicplanes/kaeso-ui";
import { api } from "~/api/client";
import { isApiError } from "~/api/errors";
import { toastApiError } from "~/api/toast-error";
import type { LegalLinksView, ProjectView } from "~/api/generated/types";
import { useMemberships, useSession } from "~/auth/session";
import { t } from "~/i18n";
import { deletionCaption } from "./org-switcher";
import { orgPath, projectPath } from "./pages";
import { forgetUserData } from "~/auth/user-data";
import { ProjectPicture } from "~/kaeso/project-picture";
import { anyLegalLink } from "./legal-links";
import { docsPage } from "~/format/docs";
import { desktopShell, switchInstance } from "./desktop";

// The dialog's host is among the shell's late listeners, which have loaded by the time a menu opens.
const openFeedback = () => void import("./listeners").then((m) => m.openFeedback());

const PERIOD = ["period", "from", "to", "by", "metric"] as const;

export function ProjectMenu({
  org,
  project,
  known,
  listed = [],
}: {
  org: string;
  project: string;
  known: ProjectView | undefined;
  listed: ProjectView[] | undefined;
}) {
  const navigate = useNavigate();
  const orgName = useSession().memberships.find((m) => m.org_id === org)?.org_name;
  const pathname = useLocation({ select: (l) => l.pathname });
  const tail = pathname.slice(projectPath(org, project).length);
  const section = tail.split("/")[1] ?? "";
  const analytics = section === "analytics";
  const search = useLocation({ select: (l) => l.search as Record<string, unknown> });
  const kept = !analytics
    ? ""
    : new URLSearchParams(
        PERIOD.flatMap((k) => {
          const v = search[k];
          return typeof v === "string" ? [[k, v]] : [];
        }),
      ).toString();
  const list = known && !listed.some((p) => p.id === project) ? [known, ...listed] : listed;
  return (
    <>
      <Menu.Group label={t("common.projects", "Projects")}>
        <Menu.RadioGroup
          value={project}
          onValueChange={(next) =>
            void navigate({ href: `${projectPath(org, next)}${analytics ? tail : section ? `/${section}` : ""}${kept ? `?${kept}` : ""}` })
          }
        >
          {list.map((p) => (
            <Menu.RadioItem key={p.id} value={p.id} closeOnClick leading={<ProjectPicture org={org} project={p} />}>
              {p.name}
            </Menu.RadioItem>
          ))}
        </Menu.RadioGroup>
      </Menu.Group>
      <Menu.Separator />
      <Menu.LinkItem icon={icons.project} href={`${orgPath(org)}/projects`}>
        {t("shell.allProjects", "All projects")}
      </Menu.LinkItem>
      <Menu.LinkItem icon={icons.organization} href={orgPath(org)}>
        {orgName ?? t("common.organization", "Organization")}
      </Menu.LinkItem>
    </>
  );
}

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
        <Menu.Item icon={icons.swap} shortcut={["shift", "mod", "o"]} onClick={switchInstance}>
          {t("shell.switchInstance", "Switch instance…")}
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
