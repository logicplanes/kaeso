import { useQuery } from "@tanstack/react-query";
import { Sheet, Skeleton } from "@logicplanes/kaeso-ui";
import { groupQuery } from "~/api/queries/groups";
import { t } from "~/i18n";
import { lazyModule } from "@logicplanes/kaeso-ui/utils";
import { onPress } from "~/shell/on-press";

export const GroupBody = onPress(
  lazyModule(() => import("./group-body"), { base: () => import.meta.url }),
  (m) => m.GroupBody,
  () => <Skeleton announce shape="fields" />,
);

export function GroupSheet({ org, groupId, onClose }: { org: string; groupId: string | undefined; onClose: () => void }) {
  const group = useQuery({ ...groupQuery(org, groupId ?? ""), enabled: !!groupId });
  return (
    <Sheet open={!!groupId} onOpenChange={(o) => !o && onClose()} modal={false} size="md" title={group.data?.name ?? t("org.group.title", "Group")}>
      {groupId && <GroupBody key={groupId} org={org} groupId={groupId} onClose={onClose} />}
    </Sheet>
  );
}
