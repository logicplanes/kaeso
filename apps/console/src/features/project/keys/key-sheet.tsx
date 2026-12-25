import { useQuery } from "@tanstack/react-query";
import { Sheet, Skeleton } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { KeyView } from "~/api/generated/types";
import { t } from "~/i18n";
import { lazyModule } from "@logicplanes/kaeso-ui/utils";
import { onPress } from "~/shell/on-press";

export const KeyBody = onPress(
  lazyModule(() => import("./key-body"), { base: () => import.meta.url }),
  (m) => m.KeyBody,
  () => <Skeleton announce shape="fields" />,
);

export const keyQuery = (org: string, project: string, key: string) => ({
  queryKey: ["orgs", org, "projects", project, "keys", "one", key],
  queryFn: async (): Promise<KeyView> =>
    data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/keys/{key}", { params: { path: { org, project, key } } })),
});

export function KeySheet({ org, project, keyId, onClose }: { org: string; project: string; keyId: string | undefined; onClose: () => void }) {
  return (
    <Sheet
      open={!!keyId}
      onOpenChange={(o) => !o && onClose()}
      modal={false}
      size="md"
      title={keyId ? <SheetTitle org={org} project={project} keyId={keyId} /> : ""}
    >
      {keyId && <KeyBody key={keyId} org={org} project={project} keyId={keyId} onClose={onClose} />}
    </Sheet>
  );
}

function SheetTitle({ org, project, keyId }: { org: string; project: string; keyId: string }) {
  const key = useQuery(keyQuery(org, project, keyId));
  return <>{key.data?.name ?? t("keys.key", "Key")}</>;
}
