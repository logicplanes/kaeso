import { useEffect, useState } from "react";
import { useQueries, useQuery } from "@tanstack/react-query";
import { KeyDisplay, Sheet, Skeleton } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { KeyView } from "~/api/generated/types";
import { limitsQuery } from "~/api/queries/limits";
import { modelAccessQuery } from "~/api/queries/members";
import { useProjectRights } from "~/auth/rights";
import { t } from "~/i18n";
import { onPress } from "~/shell/on-press";
import { useRememberRecent } from "~/shell/recent";
import { asKeyState } from "./party";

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

/** A key that takes longer than this shows that it is on its way; any sooner, and an answer just behind it would make the sheet blink. */
const LONG_WAIT = 1000;

/** The key the sheet shows: when another one is chosen, the one before it until all of the new one is there, so nothing blinks. */
function useShownKey(org: string, project: string, chosen: string | undefined): string | undefined {
  const limits = useProjectRights(org, project).has("limits.view");
  const key = chosen ?? "";
  const loading = useQueries({
    queries: [
      { ...keyQuery(org, project, key), enabled: !!chosen },
      { ...modelAccessQuery(org, project, { kind: "key", id: key }), enabled: !!chosen && limits },
      { ...limitsQuery(org, project, { key }), enabled: !!chosen && limits },
    ],
    combine: (parts) => parts.some((part) => part.isLoading),
  });
  const [shown, setShown] = useState<string>();
  const there = chosen && loading ? shown : chosen;
  if (there !== shown) setShown(there);
  useEffect(() => {
    if (!chosen || shown === undefined || shown === chosen) return;
    const timer = setTimeout(() => setShown(undefined), LONG_WAIT);
    return () => clearTimeout(timer);
  }, [chosen, shown]);
  return chosen && (shown ?? chosen);
}

export function KeySheet({ org, project, keyId: chosen, onClose }: { org: string; project: string; keyId: string | undefined; onClose: () => void }) {
  const keyId = useShownKey(org, project, chosen);
  const key = useQuery({ ...keyQuery(org, project, keyId ?? ""), enabled: !!keyId }).data;
  return (
    <Sheet
      open={!!keyId}
      onOpenChange={(o) => !o && onClose()}
      modal={false}
      size="md"
      title={keyId ? <SheetTitle org={org} project={project} keyId={keyId} /> : ""}
      subtitle={keyId && key && <KeyDisplay redacted={key.redacted} state={asKeyState(key.state)} copy />}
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
