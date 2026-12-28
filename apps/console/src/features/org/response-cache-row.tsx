import { useQuery } from "@tanstack/react-query";
import { SettingsRow } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { orgResponseCacheQuery } from "~/api/queries/orgs";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";
import { SavedSwitch } from "~/kaeso/saved-switch";

export function OrgResponseCacheRow({ org }: { org: string }) {
  const needs = useNeedsRight(org);
  const canUpdate = useOrgRights(org).has("org.update");
  const policy = useQuery(orgResponseCacheQuery(org));
  const save = useApiMutation({
    mutationFn: async (allowed: boolean) => data(await api.PATCH("/platform/v1/orgs/{org}/response-cache", { params: { path: { org } }, body: { allowed } })),
    answers: orgResponseCacheQuery(org),
    invalidates: [
      ["orgs", org, "response-cache"],
      ["orgs", org, "projects"],
    ],
    onSuccess: (p) =>
      toast.success(
        p.allowed ? t("org.responseCache.allowedToast", "Response cache allowed") : t("org.responseCache.forbiddenToast", "Response cache turned off"),
      ),
  });
  const p = policy.data;
  const unavailable = !!p && !p.available;
  const reason = !canUpdate ? needs("org.update") : unavailable ? t("org.responseCache.unavailable", "Off on this install") : undefined;
  return (
    <SettingsRow
      title={t("org.responseCache.title", "Response cache")}
      description={
        unavailable
          ? t("org.responseCache.unavailableHint", "This install doesn't offer it.")
          : !p || p.allowed
            ? t("org.responseCache.allowedHint", "Each project turns it on in its settings.")
            : t("org.responseCache.forbiddenHint", "No project can use it, and stored replies are cleared.")
      }
      control={
        p && (
          <SavedSwitch
            aria-label={t("org.responseCache.title", "Response cache")}
            checked={p.allowed && !unavailable}
            disabled={!!reason}
            {...(reason ? { disabledReason: reason } : {})}
            save={(on) => save.mutateAsync(on)}
          />
        )
      }
    />
  );
}
