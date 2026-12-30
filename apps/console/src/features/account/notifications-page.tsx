import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Banner, Section, SettingsGroup, SettingsRow } from "@logicplanes/kaeso-ui";
import { toast } from "~/shell/toast";
import { api, data } from "~/api/client";
import type { NotificationDelivery } from "~/api/generated/types";
import { notificationsQuery } from "~/api/queries/me";
import { useApiMutation } from "~/auth/mutation";
import { LoadFailed } from "~/features/org/load-failed";
import { areaName, deliveryOptions, kindWords } from "~/kaeso/notification-kinds";
import { SettingsLoading, headingLoading, SettingsPage } from "~/shell/settings-page";
import { t } from "~/i18n";
import { SavedSelect } from "~/kaeso/saved-select";
import { SavedSwitch } from "~/kaeso/saved-switch";

type Change = { kind: string; delivery: NotificationDelivery };

export function NotificationsPage() {
  const queryClient = useQueryClient();
  const current = useQuery(notificationsQuery);
  const save = useApiMutation({
    mutationFn: async ({ kind, delivery }: Change) => data(await api.PUT("/platform/v1/me/notifications", { body: { kinds: { [kind]: delivery } } })),
    onSuccess: (saved) => {
      queryClient.setQueryData(notificationsQuery.queryKey, saved);
      toast.success(t("account.notificationsSaved", "Notifications saved"));
    },
  });
  const settings = current.data;
  const sends = settings?.sends_email ?? false;
  return (
    <SettingsPage title={t("account.notifications", "Notifications")} context={t("account.title", "Account")}>
      {current.isError ? (
        <LoadFailed query={current} title={t("account.notificationsFailed", "Your notification settings couldn't load")} />
      ) : !settings ? (
        <SettingsLoading sections={[2, 2, 8].map((rows) => ({ title: headingLoading, rows }))} />
      ) : (
        <>
          {settings.areas.map((area, i) => (
            <Section key={area.area} spacing="settings" title={areaName(area)}>
              {!sends && i === 0 && (
                <Banner className="mb-12" tone="neutral" title={t("account.noEmailTitle", "This install doesn't send email")}>
                  {t("account.noEmailHint", "None of these reach you; ask an instance admin to set up SMTP.")}
                </Banner>
              )}
              <SettingsGroup fields="narrow">
                {area.kinds.map((kind) => {
                  const words = kindWords(kind);
                  return (
                    <SettingsRow
                      key={kind.kind}
                      title={words.name}
                      description={words.description}
                      value={kind.always ? t("account.alwaysSent", "Always sent") : undefined}
                      control={
                        kind.always ? undefined : kind.scheduled ? (
                          <SavedSwitch
                            aria-label={words.name}
                            checked={kind.delivery !== "off"}
                            disabled={!sends}
                            save={(on) => save.mutateAsync({ kind: kind.kind, delivery: on ? "now" : "off" })}
                          />
                        ) : (
                          <SavedSelect
                            aria-label={words.name}
                            size="sm"
                            value={kind.delivery}
                            disabled={!sends}
                            waits={save.isPending}
                            save={(v) => save.mutateAsync({ kind: kind.kind, delivery: v as NotificationDelivery })}
                            options={deliveryOptions(kind.deliveries)}
                          />
                        )
                      }
                    />
                  );
                })}
              </SettingsGroup>
            </Section>
          ))}
        </>
      )}
    </SettingsPage>
  );
}
