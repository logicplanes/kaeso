import { Button, Empty, Sheet, Skeleton, icons } from "@logicplanes/kaeso-ui";
import type { RoleView } from "~/api/generated/types";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { useRoles } from "~/kaeso/roles";
import { onPress } from "~/shell/on-press";

export const RoleBody = onPress(
  () => import("./role-body"),
  (m) => m.RoleBody,
  () => <Skeleton announce shape="fields" />,
);

export function RoleSheet({
  org,
  roleKey,
  onClose,
  onDuplicate,
}: {
  org: string;
  roleKey: string | undefined;
  onClose: () => void;
  onDuplicate: (role: RoleView) => void;
}) {
  const roles = useRoles(org);
  const [scope, id] = roleKey?.split(":") ?? [];
  const role = roles?.find((r) => r.scope === scope && r.id === id);
  return (
    <Sheet open={!!roleKey} onOpenChange={(o) => !o && onClose()} modal={false} size="lg" title={role?.name ?? common.role()}>
      {roleKey &&
        (!roles ? (
          <Skeleton announce shape="fields" />
        ) : !role ? (
          <Empty
            size="md"
            icon={icons.members}
            title={t("org.role.gone", "This role doesn't exist or was deleted.")}
            actions={
              <Button size="sm" onClick={onClose}>
                {t("org.role.back", "Back to roles")}
              </Button>
            }
          />
        ) : (
          <RoleBody key={roleKey} org={org} role={role} onClose={onClose} onDuplicate={onDuplicate} />
        ))}
    </Sheet>
  );
}
