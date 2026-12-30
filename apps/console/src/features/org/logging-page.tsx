import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AlertDialog,
  Banner,
  Button,
  DateRangePicker,
  Empty,
  Field,
  Link,
  NumberInput,
  Section,
  Select,
  SettingsGroup,
  SettingsPanel,
  SettingsRow,
  Status,
  StepDialog,
  Table,
  Tabs,
  Text,
  icons,
  typedMatches,
  type DateRange,
} from "@logicplanes/kaeso-ui";
import { handsOver } from "@logicplanes/kaeso-ui/utils";
import { FactRows, PageTabs, RowsLoading, SettingsLoading } from "~/shell/settings-page";
import { formatBytes, formatDate, formatNumber } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { OrgLogSettings } from "~/api/generated/types";
import { projectLogSettings, projectViews } from "~/api/queries/invalidation";
import { logDeletionsQuery, logSettingsQuery, logStorageQuery, orgViewKey } from "~/api/queries/orgs";
import { orgProjectsQuery, projectListKey } from "~/api/queries/projects";
import { useApiMutation } from "~/auth/mutation";
import { useOrgRights, useSession } from "~/auth/session";
import { TypeToConfirm } from "~/kaeso/type-to-confirm";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { docsPage } from "~/format/docs";
import { common } from "~/i18n/common";
import { fullDayLabel, utcDay } from "~/format/period";
import { afterUtcToday, pickedDay, UTC_DAY_PRESETS } from "~/format/picked-day";
import { toast } from "~/shell/toast";
import { LoadFailed } from "./load-failed";
import { OrgPage } from "./org-page";
import { HintAndReason, SavedField, refusal } from "~/kaeso/setting-controls";
import { OrgResponseCacheRow } from "./response-cache-row";
import { OrgStoredResponsesRow } from "./stored-responses-row";
import type { LoggingTab } from "~/api/queries/settings-prefetch";
import { useNeedsRight } from "~/auth/needs-right";
import { SavedSwitch } from "~/kaeso/saved-switch";

const ALL_PROJECTS = "all";

export function OrgLoggingPage({ org, tab }: { org: string; tab: LoggingTab }) {
  const rights = useOrgRights(org);
  const requestLogs = useSession().request_logs;
  const canStorage = rights.has("logs.storage.view");
  const shown = canStorage ? tab : "settings";
  return (
    <OrgPage org={org} title={t("org.logging.title", "Logging")} hidden={t("org.logging.hidden", "You can't see the logging settings here")} right="org.view">
      {requestLogs ? (
        <LoggingTabs org={org} shown={shown} canStorage={canStorage} />
      ) : (
        <>
          <LogsOff />
          <RequestPolicies org={org} />
        </>
      )}
    </OrgPage>
  );
}

function RequestPolicies({ org }: { org: string }) {
  return (
    <Section spacing="settings" title={common.requests()}>
      <SettingsGroup>
        <OrgResponseCacheRow org={org} />
        <OrgStoredResponsesRow org={org} />
      </SettingsGroup>
    </Section>
  );
}

function LogsOff() {
  return (
    <Section spacing="settings" title={t("org.logging.content", "Content logging")}>
      <Empty
        size="card"
        icon={icons.requestLog}
        title={t("org.logging.off", "Request logs are off on this install")}
        description={t("org.logging.offHint", "Usage, limits and budgets still count every request; instance admins can turn logs on.")}
      />
    </Section>
  );
}

function LoggingTabs({ org, shown, canStorage }: { org: string; shown: LoggingTab; canStorage: boolean }) {
  const navigate = useNavigate();
  const settings = (
    <>
      <LogSettings org={org} />
      <RequestPolicies org={org} />
    </>
  );
  if (!canStorage) return settings;
  return (
    <PageTabs
      label={t("org.logging.title", "Logging")}
      value={shown}
      onChange={(next) =>
        void navigate({ to: "/settings/orgs/$org/logging", params: { org }, search: next === "settings" ? {} : { tab: next }, replace: true })
      }
      tabs={[
        { value: "settings", label: common.settings() },
        { value: "storage", label: t("org.logging.storage", "Storage") },
        { value: "deletions", label: t("org.logging.deletions", "Deletions") },
      ]}
    >
      <Tabs.Panel value="settings">{settings}</Tabs.Panel>
      <Tabs.Panel value="storage">
        <Storage org={org} />
      </Tabs.Panel>
      <Tabs.Panel value="deletions">
        <Deletions org={org} />
      </Tabs.Panel>
    </PageTabs>
  );
}

// Values as long as the usual ones, for the texts of rows still loading.
const SHAPE = {
  media: 20 * 1024 * 1024,
  days: () => t("org.days", "{count, plural, one {# day} other {# days}}", { count: 3650 }),
};

function LogSettings({ org }: { org: string }) {
  const rights = useOrgRights(org);
  const settings = useQuery(logSettingsQuery(org));
  const s = settings.data;
  if (settings.isError) return <LoadFailed query={settings} title={t("org.logging.settingsFailed", "The log settings couldn't load")} />;
  if (!s)
    return (
      <SettingsLoading
        sections={[
          {
            title: t("org.logging.content", "Content logging"),
            rows: [
              {
                title: t("org.logging.logContent", "Log request content"),
                hint: t("org.logging.logContentHint", "Keeps request and reply bodies; projects may turn it off."),
                control: "switch",
              },
              {
                title: t("org.logging.keepMedia", "Keep media"),
                hint: t("org.logging.keepMediaHint", "Keeps images, audio and files, up to {size} a request.", { size: formatBytes(SHAPE.media) }),
                control: "switch",
              },
            ],
          },
          {
            title: t("org.logging.retention", "Retention"),
            description: t("org.logging.retentionHint", "Shortening deletes older entries; lengthening applies to new ones."),
            rows: [
              {
                title: t("org.logging.metadata", "Metadata"),
                hint: t("org.logging.metadataHint", "Timing, tokens, cost and errors; up to {days}.", { days: SHAPE.days() }),
                control: "number",
              },
              {
                title: t("org.logging.contentTitle", "Content"),
                hint: t("org.logging.contentHint", "Bodies, up to {days}, no longer than metadata.", { days: SHAPE.days() }),
                control: "number",
              },
            ],
          },
        ]}
      />
    );
  return <LogSettingsForm key={org} org={org} settings={s} canManage={rights.has("logs.settings.manage")} />;
}

type RetentionField = "metadata_retention_days" | "content_retention_days";

function LogSettingsForm({ org, settings, canManage }: { org: string; settings: OrgLogSettings; canManage: boolean }) {
  const needs = useNeedsRight(org);
  const queryClient = useQueryClient();
  const [drafts, setDrafts] = useState<Partial<Record<RetentionField, string>>>({});
  const [shortening, setShortening] = useState<{ field: RetentionField; days: number } | null>(null);
  const [confirming, setConfirming] = useState(false);
  const save = useApiMutation({
    mutationFn: async (body: { content_logging?: boolean; keep_media?: boolean } & Partial<Record<RetentionField, number>>) =>
      data(await api.PATCH("/platform/v1/orgs/{org}/logs/settings", { params: { path: { org } }, body })),
    invalidates: [["orgs", org, "logs"], orgViewKey(org), projectListKey(org), projectViews(org), projectLogSettings(org)],
    onSuccess: (saved, body) => {
      queryClient.setQueryData(logSettingsQuery(org).queryKey, saved);
      setDrafts((d) => Object.fromEntries(Object.entries(d).filter(([field, typed]) => body[field as RetentionField] !== Number(typed))));
      toast.success(
        body.keep_media !== undefined
          ? body.keep_media
            ? t("org.logging.mediaOn", "Media is kept from now on")
            : t("org.logging.mediaOff", "Media is no longer kept")
          : body.content_logging === undefined
            ? t("org.logging.retentionSaved", "Retention saved")
            : body.content_logging
              ? t("org.logging.contentOn", "Content logging turned on")
              : t("org.logging.contentOff", "Content logging turned off"),
      );
    },
    onError: () => setConfirming(false),
  });
  const metadata = drafts.metadata_retention_days ?? String(settings.metadata_retention_days);
  const content = drafts.content_retention_days ?? String(settings.content_retention_days);
  const m = Number(metadata);
  const c = Number(content);
  const whole = (n: number) => Number.isInteger(n) && n >= 1;
  const maxMetadata = t("org.days", "{count, plural, one {# day} other {# days}}", { count: settings.max_metadata_retention_days });
  const maxContent = t("org.days", "{count, plural, one {# day} other {# days}}", { count: settings.max_content_retention_days });
  const days = t("org.daysUnit", "days");
  const locked = canManage ? undefined : needs("logs.settings.manage");
  const metadataReason = !whole(m)
    ? t("org.wholeDays", "Enter whole days, at least 1")
    : m > settings.max_metadata_retention_days
      ? t("org.logging.metadataMax", "Metadata can be kept up to {days} on this install", { days: maxMetadata })
      : m < settings.content_retention_days
        ? t("org.logging.metadataShorter", "Metadata can't be kept shorter than content; shorten content first")
        : undefined;
  const contentReason = !whole(c)
    ? t("org.wholeDays", "Enter whole days, at least 1")
    : c > settings.max_content_retention_days
      ? t("org.logging.contentMax", "Content can be kept up to {days} on this install", { days: maxContent })
      : c > settings.metadata_retention_days
        ? t("org.logging.contentLonger", "Content can't be kept longer than metadata")
        : undefined;
  const saving = (field: RetentionField) => save.isPending && save.variables?.[field] !== undefined;
  const retention = (field: RetentionField, value: string, reason: string | undefined, label: string, saveLabel: string) => (
    <SavedField
      number
      changed={value !== String(settings[field])}
      reason={reason}
      error={save.variables?.[field] === Number(value) ? refusal(save.error) : undefined}
      saving={saving(field)}
      saveLabel={saveLabel}
      onSave={() => {
        const next = Number(value);
        if (next >= settings[field]) return save.mutate({ [field]: next });
        setShortening({ field, days: next });
        setConfirming(true);
      }}
      onReset={() => setDrafts(({ [field]: _, ...others }) => others)}
    >
      <NumberInput
        aria-label={label}
        size="sm"
        integer
        value={value}
        onValueChange={(v) => setDrafts((d) => ({ ...d, [field]: v }))}
        min="1"
        step="1"
        unit={days}
        disabled={!canManage}
      />
    </SavedField>
  );
  const shortDays = shortening && t("org.days", "{count, plural, one {# day} other {# days}}", { count: shortening.days });
  return (
    <div>
      <Section spacing="settings" title={t("org.logging.content", "Content logging")}>
        <SettingsGroup>
          <SettingsRow
            title={t("org.logging.logContent", "Log request content")}
            description={t("org.logging.logContentHint", "Keeps request and reply bodies; projects may turn it off.")}
            control={
              <SavedSwitch
                aria-label={t("org.logging.logContent", "Log request content")}
                checked={settings.content_logging}
                disabled={!canManage}
                {...(canManage ? {} : { disabledReason: needs("logs.settings.manage") })}
                save={(on) => save.mutateAsync({ content_logging: on })}
              />
            }
          />
          <SettingsRow
            title={t("org.logging.keepMedia", "Keep media")}
            description={t("org.logging.keepMediaHint", "Keeps images, audio and files, up to {size} a request.", {
              size: formatBytes(settings.media_bytes_per_request),
            })}
            control={
              <SavedSwitch
                aria-label={t("org.logging.keepMedia", "Keep media")}
                checked={settings.keep_media && settings.content_logging}
                disabled={!canManage || !settings.content_logging}
                {...(!canManage
                  ? { disabledReason: needs("logs.settings.manage") }
                  : settings.content_logging
                    ? {}
                    : { disabledReason: t("org.logging.keepMediaNeedsContent", "Turn on content logging first") })}
                save={(on) => save.mutateAsync({ keep_media: on })}
              />
            }
          />
        </SettingsGroup>
      </Section>
      <Section
        spacing="settings"
        title={t("org.logging.retention", "Retention")}
        description={t("org.logging.retentionHint", "Shortening deletes older entries; lengthening applies to new ones.")}
      >
        <SettingsGroup>
          <SettingsRow
            title={t("org.logging.metadata", "Metadata")}
            description={
              <HintAndReason hint={t("org.logging.metadataHint", "Timing, tokens, cost and errors; up to {days}.", { days: maxMetadata })} reason={locked} />
            }
            control={retention(
              "metadata_retention_days",
              metadata,
              metadataReason,
              t("org.logging.metadataRetention", "Metadata retention"),
              t("org.logging.saveMetadata", "Save metadata retention"),
            )}
          />
          <SettingsRow
            title={t("org.logging.contentTitle", "Content")}
            description={
              <HintAndReason hint={t("org.logging.contentHint", "Bodies, up to {days}, no longer than metadata.", { days: maxContent })} reason={locked} />
            }
            control={retention(
              "content_retention_days",
              content,
              contentReason,
              t("org.logging.contentRetention", "Content retention"),
              t("org.logging.saveContent", "Save content retention"),
            )}
          />
        </SettingsGroup>
      </Section>
      {shortening && shortDays && (
        <AlertDialog
          open={confirming}
          onOpenChange={setConfirming}
          tone="danger"
          title={
            shortening.field === "metadata_retention_days"
              ? t("org.logging.shortenMetadata", "Keep metadata for {days} only?", { days: shortDays })
              : t("org.logging.shortenContent", "Keep content for {days} only?", { days: shortDays })
          }
          description={
            shortening.field === "metadata_retention_days"
              ? t("org.logging.shortenMetadataHint", "Log entries older than {days} are deleted now, with their content; this can't be undone.", {
                  days: shortDays,
                })
              : t("org.logging.shortenContentHint", "Request and reply bodies older than {days} are deleted now; this can't be undone.", { days: shortDays })
          }
          confirmLabel={t("org.logging.shortenConfirm", "Shorten and delete")}
          loading={save.isPending}
          onConfirm={() => save.mutateAsync({ [shortening.field]: shortening.days })}
        />
      )}
    </div>
  );
}

const NUMBER = "text-nowrap";
const PHONE_HIDDEN = "hidden text-nowrap sm:table-cell";

function Storage({ org }: { org: string }) {
  const session = useSession();
  const storage = useQuery(logStorageQuery(org));
  const projects = useQuery(orgProjectsQuery(org, true));
  const s = storage.data;
  const name = (id: string) => projects.data?.find((p) => p.id === id)?.name ?? id;
  return (
    <>
      <Section spacing="settings" title={t("org.logging.totals", "Log storage in total")}>
        {storage.isError ? (
          <LoadFailed size="compact" query={storage} title={t("org.logging.storageFailed", "The log storage couldn't load")} />
        ) : s?.projects.length === 0 ? (
          <Empty
            size="card"
            icon={icons.requestLog}
            title={t("org.logging.noLogs", "No request logs yet")}
            description={t("org.logging.noLogsHint", "Storage shows here once a project has logged a request.")}
          />
        ) : (
          <FactRows
            aria-label={t("org.logging.totals", "Log storage in total")}
            loading={!s}
            items={[
              {
                label: t("org.logging.entries", "Entries"),
                value: s ? formatNumber(s.entries) : "",
                detail: s
                  ? t("org.logging.withContentCount", "{count} with content", {
                      count: formatNumber(s.projects.reduce((sum, p) => sum + p.entries_with_content, 0)),
                    })
                  : undefined,
              },
              {
                label: t("org.logging.logicalSize", "Logical size"),
                value: s ? formatBytes(s.logical_bytes) : "",
                detail: s ? t("org.logging.asReceived", "As received") : undefined,
              },
              {
                label: t("org.logging.onDisk", "On disk"),
                value: s ? formatBytes(s.estimated_disk_bytes) : "",
                detail: s ? t("org.logging.estimated", "Estimated") : undefined,
              },
            ]}
          />
        )}
      </Section>
      {s && s.projects.length > 0 && (
        <Section spacing="settings" title={t("org.logging.byProject", "Storage by project")}>
          <SettingsPanel padding="compact">
            <Table aria-label={t("org.logging.byProject", "Storage by project")}>
              <Table.Head>
                <Table.Row>
                  <Table.HeaderCell>{common.project()}</Table.HeaderCell>
                  <Table.HeaderCell align="end" className={NUMBER}>
                    {t("org.logging.entries", "Entries")}
                  </Table.HeaderCell>
                  <Table.HeaderCell align="end" className={PHONE_HIDDEN}>
                    {t("org.logging.withContent", "With content")}
                  </Table.HeaderCell>
                  <Table.HeaderCell align="end" className={PHONE_HIDDEN}>
                    {t("org.logging.logical", "Logical")}
                  </Table.HeaderCell>
                  <Table.HeaderCell align="end" className={NUMBER}>
                    {t("org.logging.onDisk", "On disk")}
                  </Table.HeaderCell>
                </Table.Row>
              </Table.Head>
              <Table.Body>
                {[...s.projects]
                  .sort((a, b) => b.entries - a.entries)
                  .map((p) => (
                    <Table.Row key={p.project_id}>
                      <Table.Cell>{name(p.project_id)}</Table.Cell>
                      <Table.Cell align="end" className={NUMBER}>
                        {formatNumber(p.entries)}
                      </Table.Cell>
                      <Table.Cell align="end" className={PHONE_HIDDEN}>
                        {formatNumber(p.entries_with_content)}
                      </Table.Cell>
                      <Table.Cell align="end" className={PHONE_HIDDEN}>
                        {formatBytes(p.logical_bytes)}
                      </Table.Cell>
                      <Table.Cell align="end" className={NUMBER}>
                        {formatBytes(p.estimated_disk_bytes)}
                      </Table.Cell>
                    </Table.Row>
                  ))}
              </Table.Body>
            </Table>
          </SettingsPanel>
        </Section>
      )}
      {session.user.is_instance_admin && (s || storage.isError) && (
        <Banner className="mt-40" tone="neutral" title={t("org.logging.backupTitle", "Back up the master keys")}>
          {tRich("org.logging.backupText", "As an instance admin, keep the master keys apart from database backups; {backups} explains how.", {
            backups: <Link href={docsPage("/self-hosting/backups")}>{t("org.logging.backupsGuide", "Backups")}</Link>,
          })}
        </Banner>
      )}
    </>
  );
}

const jobKind = (k: string): string =>
  k === "deletion"
    ? t("org.logging.kindDeletion", "Deletion")
    : k === "shrink_metadata"
      ? t("org.logging.kindShrinkMetadata", "Shorter metadata retention")
      : k === "shrink_content"
        ? t("org.logging.kindShrinkContent", "Shorter content retention")
        : k;

const jobPeriod = (from: string, to: string): string => `${fullDayLabel(utcDay(new Date(from)))} – ${fullDayLabel(utcDay(new Date(Date.parse(to) - 1)))}`;

function Deletions({ org }: { org: string }) {
  const rights = useOrgRights(org);
  const jobs = useQuery(logDeletionsQuery(org));
  const projects = useQuery(orgProjectsQuery(org, true));
  const [deleting, setDeleting] = useState(false);
  const canDelete = rights.has("logs.delete");
  const name = (id: string | null | undefined) => (id ? (projects.data?.find((p) => p.id === id)?.name ?? id) : t("org.logging.everyProject", "Every project"));
  const list = jobs.data ?? [];
  const remove = canDelete && (
    <Button size="sm" variant="danger-secondary" onClick={() => setDeleting(true)}>
      {t("org.logging.delete", "Delete logs")}
    </Button>
  );
  const none = jobs.isSuccess && list.length === 0;
  return (
    <>
      <Section spacing="settings" title={t("org.logging.deletionsTable", "Log deletions")} {...(remove && !none ? { actions: remove } : {})}>
        {jobs.isError ? (
          <LoadFailed query={jobs} title={t("org.logging.deletionsFailed", "The deletions couldn't load")} size="compact" />
        ) : jobs.isPending ? (
          <RowsLoading rows={3} />
        ) : none ? (
          <Empty
            ref={handsOver}
            size="card"
            icon={icons.delete}
            title={t("org.logging.noDeletions", "No deletions yet")}
            description={t("org.logging.noDeletionsHint", "Every deletion of a period's logs is listed here.")}
            actions={remove}
          />
        ) : (
          <SettingsPanel padding="compact">
            <Table aria-label={t("org.logging.deletionsTable", "Log deletions")}>
              <Table.Head>
                <Table.Row>
                  <Table.HeaderCell>{t("org.logging.kind", "Kind")}</Table.HeaderCell>
                  <Table.HeaderCell className={PHONE_HIDDEN}>{t("org.logging.period", "Period")}</Table.HeaderCell>
                  <Table.HeaderCell className={PHONE_HIDDEN}>{common.project()}</Table.HeaderCell>
                  <Table.HeaderCell>{t("org.logging.state", "State")}</Table.HeaderCell>
                  <Table.HeaderCell align="end" className={NUMBER}>
                    {t("org.logging.doneAt", "Done")}
                  </Table.HeaderCell>
                </Table.Row>
              </Table.Head>
              <Table.Body>
                {list.map((j) => (
                  <Table.Row key={j.id}>
                    <Table.Cell>
                      <span className="flex flex-col gap-2">
                        {jobKind(j.kind)}
                        <Text variant="small" tone="secondary" className="break-keep sm:hidden">
                          {jobPeriod(j.from, j.to)}
                        </Text>
                        <Text variant="small" tone="secondary" className="sm:hidden">
                          {name(j.project_id)}
                        </Text>
                        {j.last_error && (
                          <Text variant="small" tone="secondary">
                            {t("org.logging.retrying", "Retrying: {error}", { error: j.last_error })}
                          </Text>
                        )}
                      </span>
                    </Table.Cell>
                    <Table.Cell className={PHONE_HIDDEN}>{jobPeriod(j.from, j.to)}</Table.Cell>
                    <Table.Cell className="hidden sm:table-cell">{name(j.project_id)}</Table.Cell>
                    <Table.Cell className={NUMBER}>
                      <Status tone={j.state === "done" ? "neutral" : "info"}>
                        {j.state === "done" ? t("org.logging.done", "Done") : t("org.logging.queued", "Queued")}
                      </Status>
                    </Table.Cell>
                    <Table.Cell align="end" className={NUMBER}>
                      {j.done_at ? formatDate(j.done_at) : t("org.logging.notYet", "Not yet")}
                    </Table.Cell>
                  </Table.Row>
                ))}
              </Table.Body>
            </Table>
          </SettingsPanel>
        )}
      </Section>
      {deleting && <DeleteLogsDialog org={org} onClose={() => setDeleting(false)} />}
    </>
  );
}

function DeleteLogsDialog({ org, onClose }: { org: string; onClose: () => void }) {
  const projects = useQuery(orgProjectsQuery(org, true));
  const [range, setRange] = useState<DateRange | null>(null);
  const [project, setProject] = useState(ALL_PROJECTS);
  const [typed, setTyped] = useState("");
  const remove = useApiMutation({
    mutationFn: async ({ from, to }: { from: Date; to: Date }) =>
      data(
        await api.POST("/platform/v1/orgs/{org}/logs/deletions", {
          params: { path: { org } },
          body: {
            from: `${pickedDay(from)}T00:00:00Z`,
            to: new Date(Date.parse(`${pickedDay(to)}T00:00:00Z`) + 86_400_000).toISOString(),
            ...(project === ALL_PROJECTS ? {} : { project }),
          },
        }),
      ),
    invalidates: [["orgs", org, "logs"]],
    onSuccess: () => {
      toast(t("org.logging.queuedToast", "Deletion queued; it runs in the background"));
      onClose();
    },
  });
  const periodReason = !range?.from || !range.to ? t("org.logging.choosePeriod", "Choose the period") : undefined;
  const word = t("org.logging.confirmWord", "delete");
  const typedWord = typedMatches(typed, word);
  return (
    <StepDialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("org.logging.deleteTitle", "Delete request logs")}
      tone="danger"
      submitLabel={t("org.logging.delete", "Delete logs")}
      submitting={remove.isPending}
      onSubmit={() => range?.from && range.to && typedWord && remove.mutate({ from: range.from, to: range.to })}
      steps={[
        {
          id: "what",
          description: t("org.logging.cannotRecover", "Deleted entries can't be recovered; usage and costs stay."),
          blockedReason: periodReason ?? (typedWord ? undefined : t("org.logging.typeToConfirm", "Type {word} to confirm", { word })),
          content: (
            <div className="flex flex-col gap-16">
              <Field
                label={t("org.logging.period", "Period")}
                description={
                  range?.from && range.to
                    ? t("org.logging.days", "{from} to {to}, whole UTC days.", {
                        from: fullDayLabel(pickedDay(range.from)),
                        to: fullDayLabel(pickedDay(range.to)),
                      })
                    : t("org.logging.daysHint", "Whole UTC days.")
                }
              >
                <DateRangePicker
                  aria-label={t("org.logging.period", "Period")}
                  fullWidth
                  value={range}
                  onValueChange={setRange}
                  presets={UTC_DAY_PRESETS}
                  disabledDays={(d) => afterUtcToday(d)}
                />
              </Field>
              <Select
                label={common.project()}
                fullWidth
                value={project}
                onValueChange={setProject}
                options={[
                  { value: ALL_PROJECTS, label: t("org.logging.everyProject", "Every project") },
                  ...(projects.data ?? []).map((p) => ({ value: p.id, label: p.name })),
                ]}
              />
              <TypeToConfirm word={word} value={typed} onChange={setTyped} />
            </div>
          ),
        },
      ]}
    />
  );
}
