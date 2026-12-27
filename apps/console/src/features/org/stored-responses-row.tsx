import { useQuery } from "@tanstack/react-query";
import { SettingsRow } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { orgStoredResponsesQuery } from "~/api/queries/orgs";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";
import { SavedSwitch } from "~/kaeso/saved-switch";

export function OrgStoredResponsesRow({ org }: { org: string }) {
  const needs = useNeedsRight(org);
  const canUpdate = useOrgRights(org).has("org.update");
  const policy = useQuery(orgStoredResponsesQuery(org));
  const save = useApiMutation({
    mutationFn: async (allowed: boolean) => data(await api.PATCH("/platform/v1/orgs/{org}/stored-responses", { params: { path: { org } }, body: { allowed } })),
    answers: orgStoredResponsesQuery(org),
    invalidates: [
      ["orgs", org, "stored-responses"],
      ["orgs", org, "projects"],
    ],
    onSuccess: (p) =>
      toast.success(
        p.allowed ? t("org.storedResponses.allowedToast", "Stored responses allowed") : t("org.storedResponses.forbiddenToast", "Stored responses turned off"),
      ),
  });
  const p = policy.data;
  const reason = !canUpdate ? needs("org.update") : undefined;
  return (
    <SettingsRow
      title={t("org.storedResponses.title", "Stored responses")}
      description={
        !p || p.allowed
          ? t("org.storedResponses.allowedHint", "Projects may let apps continue responses OpenAI keeps.")
          : t("org.storedResponses.forbiddenHint", "Apps must send each conversation whole.")
      }
      control={
        p && (
          <SavedSwitch
            aria-label={t("org.storedResponses.title", "Stored responses")}
            checked={p.allowed}
            disabled={!!reason}
            {...(reason ? { disabledReason: reason } : {})}
            save={(on) => save.mutateAsync(on)}
          />
        )
      }
    />
  );
}
