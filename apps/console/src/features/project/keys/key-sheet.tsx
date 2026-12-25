import { useQuery } from "@tanstack/react-query";
import { Sheet, Skeleton } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { KeyView } from "~/api/generated/types";
import { t } from "~/i18n";
import { onPress } from "~/shell/on-press";
import { useRememberRecent } from "~/shell/recent";

export const KeyBody = onPress(
  () => import("./key-body"),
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
  // Here and not with the details, whose code can come after the sheet is closed again: opening it counts.
  useRememberRecent(key.data ? { kind: "key", id: keyId, label: key.data.name, href: `/orgs/${org}/projects/${project}/keys?key=${keyId}` } : null);
  return <>{key.data?.name ?? t("keys.key", "Key")}</>;
}
