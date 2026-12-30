import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Empty, NumberInput, Section, SettingsGroup, SettingsRow, icons } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { SettingsView } from "~/api/generated/types";
import { instanceSettingsQuery } from "~/api/queries/instance";
import { useApiMutation } from "~/auth/mutation";
import { useRequestLogs } from "~/auth/session";
import { toast } from "~/shell/toast";
import { SettingsLoading } from "~/shell/settings-page";
import { LoadFailed } from "~/features/org/load-failed";
import { InstancePage } from "./instance-page";
import { SavedField, refusal } from "~/kaeso/setting-controls";
import { t } from "~/i18n";

export function InstanceLoggingPage() {
  const requestLogs = useRequestLogs();
  const settings = useQuery({ ...instanceSettingsQuery, enabled: requestLogs });
  const s = settings.data;
  return (
    <InstancePage title={t("shell.settings.logging", "Logging")}>
      {!requestLogs ? (
        <Section spacing="settings" title={t("instance.retention", "Request log retention")}>
          <Empty
            size="card"
            icon={icons.requestLog}
            title={t("instance.logsOff", "Request logs are off on this install")}
            description={t("instance.logsOffHint", "Set KAESO_CLICKHOUSE_URL and restart the gateway to keep request logs.")}
          />
        </Section>
      ) : settings.isError ? (
        <LoadFailed query={settings} title={t("instance.settingsFailed", "The instance settings couldn't load")} />
      ) : !s ? (
        <SettingsLoading
          sections={[
            {
              title: t("instance.retention", "Request log retention"),
              rows: [
                {
                  title: t("instance.metadataDefault", "Metadata, by default"),
                  hint: t("instance.metadataHint", "Timing, tokens, cost and errors."),
                  control: "number",
                },
                { title: t("instance.contentDefault", "Content, by default"), hint: t("instance.contentHint", "Request and reply bodies."), control: "number" },
                {
                  title: t("instance.metadataMax", "Metadata, at most"),
                  hint: t("instance.metadataMaxHint", "No organization keeps metadata longer."),
                  control: "number",
                },
                {
                  title: t("instance.contentMax", "Content, at most"),
                  hint: t("instance.contentMaxHint", "No organization keeps bodies longer."),
                  control: "number",
                },
              ],
            },
          ]}
        />
      ) : (
        <Retention settings={s} />
      )}
    </InstancePage>
  );
}

type RetentionField = "metadata_retention_days" | "content_retention_days" | "max_metadata_retention_days" | "max_content_retention_days";

function Retention({ settings }: { settings: SettingsView }) {
  const queryClient = useQueryClient();
  const [drafts, setDrafts] = useState<Partial<Record<RetentionField, string>>>({});
  const draft = (field: RetentionField) => drafts[field] ?? String(settings[field]);
  const [saving, setSaving] = useState<RetentionField | null>(null);
  const save = useApiMutation({
    mutationFn: async (body: Partial<Record<RetentionField, number>>) => data(await api.PATCH("/platform/v1/instance/settings", { body })),
    invalidates: [["instance", "settings"]],
    onSuccess: (saved, body) => {
      queryClient.setQueryData(instanceSettingsQuery.queryKey, saved);
      setDrafts((d) => Object.fromEntries(Object.entries(d).filter(([field, typed]) => body[field as RetentionField] !== Number(typed))));
      toast.success(t("instance.retentionSaved", "Retention saved"));
    },
  });
  const next = (field: RetentionField) => ({ ...settings, [field]: Number(draft(field)) });
  const reason = (field: RetentionField): string | undefined => {
    const v = Number(draft(field));
    const s = next(field);
    if (!Number.isInteger(v) || v < 1) return t("instance.wholeDays", "Enter whole days, at least 1");
    if (s.metadata_retention_days > s.max_metadata_retention_days) return t("instance.metadataAboveMax", "The default metadata retention is above its maximum");
    if (s.content_retention_days > s.max_content_retention_days) return t("instance.contentAboveMax", "The default content retention is above its maximum");
    if (s.content_retention_days > s.metadata_retention_days || s.max_content_retention_days > s.max_metadata_retention_days)
      return t("instance.contentLongerThanMetadata", "Content can't be kept longer than metadata");
    return undefined;
  };
  const control = (field: RetentionField, label: string, saveLabel: string) => (
    <SavedField
      number
      changed={draft(field) !== String(settings[field])}
      reason={reason(field)}
      error={save.variables?.[field] === Number(draft(field)) ? refusal(save.error) : undefined}
      saving={save.isPending && saving === field}
      saveLabel={saveLabel}
      onSave={() => {
        setSaving(field);
        save.mutate({ [field]: Number(draft(field)) });
      }}
      onReset={() => setDrafts(({ [field]: _, ...others }) => others)}
    >
      <NumberInput
        aria-label={label}
        size="sm"
        integer
        value={draft(field)}
        onValueChange={(v) => setDrafts((d) => ({ ...d, [field]: v }))}
        min="1"
        step="1"
        unit={t("instance.daysUnit", "days")}
      />
    </SavedField>
  );
  return (
    <Section spacing="settings" title={t("instance.retention", "Request log retention")}>
      <SettingsGroup>
        <SettingsRow
          title={t("instance.metadataDefault", "Metadata, by default")}
          description={t("instance.metadataHint", "Timing, tokens, cost and errors.")}
          control={control(
            "metadata_retention_days",
            t("instance.metadataDefaultLabel", "Default metadata retention"),
            t("instance.saveMetadataDefault", "Save default metadata retention"),
          )}
        />
        <SettingsRow
          title={t("instance.contentDefault", "Content, by default")}
          description={t("instance.contentHint", "Request and reply bodies.")}
          control={control(
            "content_retention_days",
            t("instance.contentDefaultLabel", "Default content retention"),
            t("instance.saveContentDefault", "Save default content retention"),
          )}
        />
        <SettingsRow
          title={t("instance.metadataMax", "Metadata, at most")}
          description={t("instance.metadataMaxHint", "No organization keeps metadata longer.")}
          control={control(
            "max_metadata_retention_days",
            t("instance.metadataMaxLabel", "Maximum metadata retention"),
            t("instance.saveMetadataMax", "Save maximum metadata retention"),
          )}
        />
        <SettingsRow
          title={t("instance.contentMax", "Content, at most")}
          description={t("instance.contentMaxHint", "No organization keeps bodies longer.")}
          control={control(
            "max_content_retention_days",
            t("instance.contentMaxLabel", "Maximum content retention"),
            t("instance.saveContentMax", "Save maximum content retention"),
          )}
        />
      </SettingsGroup>
    </Section>
  );
}
