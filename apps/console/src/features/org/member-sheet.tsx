import { useQuery } from "@tanstack/react-query";
import { Sheet, Skeleton } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { MemberView } from "~/api/generated/types";
import { t } from "~/i18n";
import { lazyModule } from "@logicplanes/kaeso-ui/utils";
import { onPress } from "~/shell/on-press";

export const MemberBody = onPress(
  lazyModule(() => import("./member-body"), { base: () => import.meta.url }),
  (m) => m.MemberBody,
  () => <Skeleton announce shape="fields" />,
);

export const memberQuery = (org: string, user: string) => ({
  queryKey: ["orgs", org, "members", "one", user],
  queryFn: async (): Promise<MemberView> => data(await api.GET("/platform/v1/orgs/{org}/members/{user}", { params: { path: { org, user } } })),
});

export function OrgMemberSheet({ org, userId, onClose }: { org: string; userId: string | undefined; onClose: () => void }) {
  const member = useQuery({ ...memberQuery(org, userId ?? ""), enabled: !!userId });
  return (
    <Sheet open={!!userId} onOpenChange={(o) => !o && onClose()} modal={false} size="md" title={member.data?.user.name ?? t("org.member.title", "Member")}>
      {userId && <MemberBody key={userId} org={org} userId={userId} onClose={onClose} />}
    </Sheet>
  );
}
