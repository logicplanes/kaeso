import { useQuery } from "@tanstack/react-query";
import { Sheet, Skeleton } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { ProjectMemberView } from "~/api/generated/types";
import { t } from "~/i18n";
import { onPress } from "~/shell/on-press";
import { useRememberRecent } from "~/shell/recent";

export const MemberBody = onPress(
  () => import("./member-body"),
  (m) => m.MemberBody,
  () => <Skeleton announce shape="fields" />,
);

export const memberQuery = (org: string, project: string, user: string) => ({
  queryKey: ["orgs", org, "projects", project, "members", "one", user],
  queryFn: async (): Promise<ProjectMemberView> =>
    data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/members/{user}", { params: { path: { org, project, user } } })),
});

export function MemberSheet({ org, project, userId, onClose }: { org: string; project: string; userId: string | undefined; onClose: () => void }) {
  const member = useQuery({ ...memberQuery(org, project, userId ?? ""), enabled: !!userId });
  // Here and not with the details, whose code can come after the sheet is closed again: opening it counts.
  useRememberRecent(
    userId && member.data
      ? { kind: "member", id: userId, label: member.data.user.name, href: `/orgs/${org}/projects/${project}/members?member=${userId}` }
      : null,
  );
  return (
    <Sheet
      open={!!userId}
      onOpenChange={(o) => !o && onClose()}
      modal={false}
      size="md"
      title={member.data?.user.name ?? t("project.members.member", "Member")}
    >
      {userId && <MemberBody key={userId} org={org} project={project} userId={userId} onClose={onClose} />}
    </Sheet>
  );
}
