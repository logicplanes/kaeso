import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Button, SettingsGroup, SettingsRow, Section, Status, Text, Tooltip } from "@logicplanes/kaeso-ui";
import { api, data as body } from "~/api/client";
import { useApiMutation } from "~/auth/mutation";
import { toast } from "~/shell/toast";
import { formatBytes, formatNumber, formatRelative } from "@logicplanes/kaeso-ui/format";
import type { ModelDataView } from "~/api/generated/types";
import { instanceSettingsQuery, systemQuery } from "~/api/queries/instance";
import { SettingsLoading } from "~/shell/settings-page";
import { LoadFailed } from "~/features/org/load-failed";
import { InstancePage } from "./instance-page";
import { Mail } from "./mail-settings";
import { SettingsToCheck } from "./settings-to-check";
import { t } from "~/i18n";

const statuses = (): Record<string, { tone: "success" | "warning" | "danger"; label: string }> => ({
  ready: { tone: "success", label: t("instance.ready", "Ready") },
  degraded: { tone: "warning", label: t("instance.degraded", "Degraded") },
  not_ready: { tone: "danger", label: t("instance.notReady", "Not ready") },
});

const SERVICE = { postgres: "PostgreSQL", clickhouse: "ClickHouse", valkey: "Valkey" };

function ModelData({ data }: { data: ModelDataView }) {
  const queryClient = useQueryClient();
  // A failed fetch is recorded too, so the card refreshes either way to show its result.
  const sync = useApiMutation({
    mutationFn: async () => body(await api.POST("/platform/v1/instance/kpmr/sync")),
    onSuccess: (r) =>
      void toast.success(
        r.status === "applied"
          ? t("instance.syncApplied", "New model data applied: {count, plural, one {# price change} other {# price changes}}", { count: r.price_changes })
          : t("instance.syncUnchanged", "The model data is current"),
      ),
    onSettled: () => void queryClient.invalidateQueries({ queryKey: systemQuery.queryKey }),
  });
  const lastSync = data.last_attempt_at ? (
    data.last_error ? (
      <Tooltip content={data.last_error}>
        <span className="inline-flex">
          <Status tone="danger">{t("instance.failed", "Failed")}</Status>
        </span>
      </Tooltip>
    ) : (
      <Status tone="success">{t("instance.succeeded", "Succeeded")}</Status>
    )
  ) : (
    <Text tone="secondary">{t("instance.noneYet", "None yet")}</Text>
  );
  return (
    <Section
      spacing="settings"
      title={t("instance.modelData", "Model data")}
      description={t("instance.modelDataHint", "Model names, limits and prices from KPMR, Kaeso's model registry.")}
    >
      <SettingsGroup>
        <SettingsRow
          title={t("instance.dataInUse", "Data in use")}
          description={
            data.built_in
              ? t("instance.snapshot", "Snapshot, {when}", { when: formatRelative(data.fetched_at) })
              : t("instance.fetched", "Fetched {when}", { when: formatRelative(data.fetched_at) })
          }
          control={
            <Text tabular tone="secondary">
              {t("instance.modelCount", "{count, plural, one {# model} other {# models}}", { count: data.model_count })}
            </Text>
          }
        />
        <SettingsRow title={t("instance.source", "Source")} description={data.url} control={<Text tone="secondary">KPMR</Text>} />
        <SettingsRow
          title={t("instance.autoSync", "Automatic sync")}
          description={t("instance.gatewaySetting", "Gateway setting")}
          control={<Status tone={data.sync_enabled ? "success" : "neutral"}>{data.sync_enabled ? t("common.on", "On") : t("common.off", "Off")}</Status>}
        />
        <SettingsRow
          title={t("instance.lastSync", "Last sync")}
          description={data.last_attempt_at ? formatRelative(data.last_attempt_at) : undefined}
          control={
            <div className="flex items-center gap-12">
              {lastSync}
              <Button
                size="sm"
                loading={sync.isPending}
                disabled={!data.sync_enabled}
                {...(data.sync_enabled ? {} : { disabledReason: t("instance.syncOff", "Sync is off; set KAESO_KPMR_SYNC=true to fetch model data") })}
                onClick={() => sync.mutate()}
              >
                {t("instance.syncNow", "Sync now")}
              </Button>
            </div>
          }
        />
      </SettingsGroup>
    </Section>
  );
}

export function InstanceSystemPage() {
  const system = useQuery({ ...systemQuery, refetchInterval: 10_000 });
  const settings = useQuery(instanceSettingsQuery);
  const s = system.data;
  const status = statuses()[s?.status ?? ""] ?? { tone: "warning" as const, label: s?.status ?? "" };
  const size = (bytes: number | null | undefined) => (bytes == null ? t("common.unknown", "Unknown") : formatBytes(bytes));
  const service = (state: string) =>
    state === "off" ? (
      <Status tone="neutral">{t("instance.off", "Off")}</Status>
    ) : (
      <Status tone={state === "ok" ? "success" : "danger"}>{state === "ok" ? t("instance.up", "Up") : t("instance.down", "Down")}</Status>
    );
  const logsOff = s?.clickhouse === "off";
  return (
    <InstancePage title={t("instance.system", "System")}>
      {/* A refetch without data puts the query back to pending; keep saying it failed until it succeeds. */}
      {!s && (system.isError || system.errorUpdatedAt > 0) ? (
        <LoadFailed query={system} title={t("instance.systemFailed", "The system status couldn't load")} />
      ) : !s ? (
        <SettingsLoading
          sections={[
            {
              title: t("instance.gateway", "Gateway"),
              rows: [
                { title: t("common.status", "Status"), control: "value" },
                { title: t("instance.version", "Version"), control: "value" },
              ],
            },
            {
              title: t("instance.services", "Services"),
              description: t("instance.servicesHint", "Refreshed every 10 seconds."),
              rows: [
                { title: SERVICE.postgres, hint: t("instance.postgresHint", "Users, organizations, keys, settings and usage."), control: "value" },
                { title: SERVICE.clickhouse, hint: t("instance.clickhouseHint", "Request logs."), control: "value" },
                { title: SERVICE.valkey, hint: t("instance.valkeyHint", "Limits and caches."), control: "value" },
              ],
            },
          ]}
        />
      ) : (
        <>
          {/* A gateway of the version before, still running during an update, lists none. */}
          <SettingsToCheck settings={s.settings_to_check ?? []} />
          <Section spacing="settings" title={t("instance.gateway", "Gateway")}>
            <SettingsGroup>
              <SettingsRow title={t("common.status", "Status")} control={<Status tone={status.tone}>{status.label}</Status>} />
              <SettingsRow title={t("instance.version", "Version")} control={<Text tone="secondary">{s.version}</Text>} />
            </SettingsGroup>
          </Section>
          <Section spacing="settings" title={t("instance.services", "Services")} description={t("instance.servicesHint", "Refreshed every 10 seconds.")}>
            <SettingsGroup>
              <SettingsRow
                title={SERVICE.postgres}
                description={t("instance.postgresHint", "Users, organizations, keys, settings and usage.")}
                control={service(s.postgres)}
              />
              <SettingsRow
                title={SERVICE.clickhouse}
                description={logsOff ? t("instance.clickhouseOffHint", "Not set up, so request logs are off.") : t("instance.clickhouseHint", "Request logs.")}
                control={service(s.clickhouse)}
              />
              <SettingsRow title={SERVICE.valkey} description={t("instance.valkeyHint", "Limits and caches.")} control={service(s.valkey)} />
            </SettingsGroup>
          </Section>
          {!logsOff && (
            <Section spacing="settings" title={t("instance.logBuffer", "Request log buffer")}>
              <SettingsGroup>
                <SettingsRow
                  title={t("instance.waiting", "Waiting")}
                  description={t("instance.waitingHint", "Entries this instance holds until ClickHouse takes them.")}
                  control={
                    <Text tabular tone="secondary">
                      {formatNumber(s.log_buffer.rows)}
                    </Text>
                  }
                />
                <SettingsRow
                  title={t("instance.dropped", "Dropped since start")}
                  description={
                    s.log_buffer.dropped > 0
                      ? t("instance.droppedHint", "The buffer was full: these requests have no log entry.")
                      : t("instance.droppedNone", "Every request since the start was logged.")
                  }
                  control={
                    <Text tabular tone={s.log_buffer.dropped > 0 ? "danger" : "secondary"}>
                      {formatNumber(s.log_buffer.dropped)}
                    </Text>
                  }
                />
              </SettingsGroup>
            </Section>
          )}
          <Section
            spacing="settings"
            title={t("instance.storage", "Storage")}
            description={t("instance.storageHint", "The whole install; each organization shows its own on its Logging page.")}
          >
            <SettingsGroup>
              <SettingsRow
                title={SERVICE.postgres}
                control={
                  <Text tabular tone="secondary">
                    {size(s.storage.postgres_bytes)}
                  </Text>
                }
              />
              {!logsOff && (
                <>
                  <SettingsRow
                    title={SERVICE.clickhouse}
                    control={
                      <Text tabular tone="secondary">
                        {size(s.storage.clickhouse_bytes_on_disk)}
                      </Text>
                    }
                  />
                  <SettingsRow
                    title={t("instance.logEntries", "Request log entries")}
                    control={
                      <Text tabular tone="secondary">
                        {s.storage.request_log_rows == null ? t("common.unknown", "Unknown") : formatNumber(s.storage.request_log_rows)}
                      </Text>
                    }
                  />
                </>
              )}
            </SettingsGroup>
          </Section>
          <ModelData data={s.model_data} />
          {settings.data && <Mail settings={settings.data} />}
        </>
      )}
    </InstancePage>
  );
}
