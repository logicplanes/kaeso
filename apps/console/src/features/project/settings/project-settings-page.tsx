import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AlertDialog,
  AppFrame,
  Button,
  DialogScope,
  Field,
  Input,
  CopyButton,
  NumberInput,
  SettingsGroup,
  SettingsRow,
  Section,
  Switch,
  Text,
} from "@logicplanes/kaeso-ui";
import { SettingsLoading } from "~/shell/settings-page";
import { awaitingFirst } from "~/api/first-answer";
import { toast } from "~/shell/toast";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import { modelLifecycleQuery, projectLogSettingsQuery, projectUsageCostQuery } from "~/api/queries/project-settings";
import { orgQuery } from "~/api/queries/orgs";
import { projectListKey, projectQuery, projectViewKey } from "~/api/queries/projects";
import { useApiMutation } from "~/auth/mutation";
import { PictureControl, toPictureUpload } from "~/kaeso/picture";
import { useProjectColors } from "~/kaeso/project-picture";
import { ProjectHeader } from "~/shell/project-header";
import { GuardrailsSection } from "./guardrails-section";
import { ResponseCacheSection } from "./response-cache-section";
import { RetriesSection } from "./retries-section";
import { StoredResponsesSection } from "./stored-responses-section";
import { UsageCostSection } from "./usage-cost-section";
import { ModelLifecycleSection } from "./model-lifecycle-section";
import { useProjectRights } from "~/auth/rights";
import { useRequestLogs } from "~/auth/session";
import { useNeedsRight } from "~/auth/needs-right";
import { lazyReady } from "~/shell/lazy-ready";
import { t } from "~/i18n";
import { common } from "~/i18n/common";

// Its code loads with the pages that show it, so its chunk isn't named in every page's first load (scripts/budget.mjs);
// the route starts it with the page's data, and this page's copy draws in the page's own frame once it's in.
const AllowedNetworksSection = lazyReady(() => import("~/kaeso/allowed-networks-section").then((m) => m.AllowedNetworksSection));
void Promise.allSettled([AllowedNetworksSection.preload()]);

export function ProjectSettingsPage({ org, project }: { org: string; project: string }) {
  const rights = useProjectRights(org, project);
  const requestLogs = useRequestLogs();
  const view = useQuery(projectQuery(org, project));
  // Model retirement's rows describe their setting only once it's in, so drawn without it the rows grew and pushed Archive
  // down. The page waits for its first answer; it loads beside the project.
  const models = rights.has("models.view");
  const lifecycle = useQuery({ ...modelLifecycleQuery(org, project), enabled: models });
  // Cost in replies describes its setting only once it's in, the same way.
  const usageCost = useQuery(projectUsageCostQuery(org, project));
  const p = view.data;
  return (
    <>
      <ProjectHeader org={org} project={project} page={common.settings()} path="settings" />
      <AppFrame.Body padding="page">
        <div className="flex w-full max-w-720 flex-col">
          {!p || awaitingFirst(usageCost) || (models && awaitingFirst(lifecycle)) ? (
            <SettingsLoading rows={4} />
          ) : (
            <>
              <General
                org={org}
                project={project}
                name={p.name}
                src={p.avatar_url}
                archived={!!p.archived_at}
                id={p.id}
                createdAt={p.created_at}
                canUpdate={rights.has("project.update")}
              />
              {rights.has("security.key_policy.project.manage") && (
                <KeyLifetime org={org} project={project} days={p.max_key_lifetime_days ?? null} archived={!!p.archived_at} />
              )}
              {rights.has("security.allowed_networks.project.manage") && (
                <AllowedNetworksSection
                  spacing="settings"
                  networks={p.allowed_networks}
                  description={t("project.settings.networksDescription", "Where this project's keys work from, inside the organization's list.")}
                  empty={t("project.settings.networksEmpty", "The organization's networks apply.")}
                  hint={t("project.settings.networksHint", "One network per line, inside the organization's list; empty leaves just that list.")}
                  canEdit={!p.archived_at}
                  warnsOwnAddress
                  invalidates={[projectViewKey(org, project)]}
                  save={async (allowed_networks) =>
                    data(
                      await api.PUT("/platform/v1/orgs/{org}/projects/{project}/allowed-networks", {
                        params: { path: { org, project } },
                        body: { allowed_networks },
                      }),
                    )
                  }
                />
              )}
              {requestLogs && <ContentLogging org={org} project={project} canChange={rights.has("logs.content.manage")} archived={!!p.archived_at} />}
              <RetriesSection org={org} project={project} retries={p.retries} canChange={rights.has("project.update")} archived={!!p.archived_at} />
              <ResponseCacheSection org={org} project={project} canChange={rights.has("project.update")} archived={!!p.archived_at} />
              <GuardrailsSection org={org} project={project} />
              <StoredResponsesSection org={org} project={project} canChange={rights.has("project.update")} archived={!!p.archived_at} />
              <UsageCostSection org={org} project={project} canChange={rights.has("project.update")} archived={!!p.archived_at} />
              {rights.has("models.view") && (
                <ModelLifecycleSection org={org} project={project} canChange={rights.has("models.manage")} archived={!!p.archived_at} />
              )}
              {p.archived_at ? <ArchivedOn date={p.archived_at} /> : rights.has("project.archive") && <Archive org={org} project={project} name={p.name} />}
            </>
          )}
        </div>
      </AppFrame.Body>
    </>
  );
}

function General({
  org,
  project,
  name,
  src,
  archived,
  id,
  createdAt,
  canUpdate,
}: {
  org: string;
  project: string;
  name: string;
  src: string | null | undefined;
  archived: boolean;
  id: string;
  createdAt: string;
  canUpdate: boolean;
}) {
  const needs = useNeedsRight(org, project);
  const [draft, setDraft] = useState(name);
  const rename = useApiMutation({
    mutationFn: async (next: string) =>
      data(await api.PATCH("/platform/v1/orgs/{org}/projects/{project}", { params: { path: { org, project } }, body: { name: next } })),
    invalidates: [projectListKey(org), projectViewKey(org, project), ["me", "memberships"], ["session"]],
    onSuccess: () => toast.success(t("project.settings.renamed", "Project renamed")),
  });
  const next = draft.trim();
  const locked = !canUpdate ? needs("project.update") : archived ? archivedReadOnly() : undefined;
  const reason = locked ?? (!next ? t("org.general.enterName", "Enter a name") : next === name ? t("org.noChange", "No change to save") : undefined);
  return (
    <Section title={common.project()}>
      <SettingsGroup>
        <PictureRow
          org={org}
          project={project}
          name={name}
          src={src}
          disabledReason={!canUpdate ? needs("project.update") : archived ? archivedReadOnly() : undefined}
        />
        <SettingsRow
          title={common.name()}
          description={t("project.settings.nameHint", "Shown in the sidebar and in request logs.")}
          control={
            <Field error={fieldError(rename.error, "name")}>
              <div className="flex min-w-0 items-center gap-8">
                <div className="w-240 min-w-0">
                  <Input
                    aria-label={t("project.settings.projectName", "Project name")}
                    size="sm"
                    value={draft}
                    maxLength={100}
                    disabled={!canUpdate || archived}
                    onChange={(e) => {
                      setDraft(e.target.value);
                      if (rename.isError) rename.reset();
                    }}
                    onKeyDown={(e) => e.key === "Enter" && !reason && !rename.isPending && rename.mutate(next)}
                  />
                </div>
                <Button
                  size="sm"
                  disabled={!!reason}
                  {...(reason && !locked ? { disabledReason: reason } : {})}
                  loading={rename.isPending}
                  onClick={() => rename.mutate(next)}
                >
                  {common.save()}
                </Button>
              </div>
            </Field>
          }
        />
        <SettingsRow
          title={t("project.settings.id", "Project id")}
          description={t("project.settings.idHint", "Used by the Platform API.")}
          control={<CopyButton display="inline" value={id} label={t("project.settings.copyId", "Copy project id")} />}
        />
        <SettingsRow title={common.created()} control={<Text tone="secondary">{formatDate(createdAt)}</Text>} />
      </SettingsGroup>
    </Section>
  );
}

function PictureRow({
  org,
  project,
  name,
  src,
  disabledReason,
}: {
  org: string;
  project: string;
  name: string;
  src: string | null | undefined;
  disabledReason: string | undefined;
}) {
  const color = useProjectColors(org).get(project);
  const path = { params: { path: { org, project } } };
  const invalidates = [projectListKey(org), projectViewKey(org, project), ["me", "memberships"], ["orgs", org, "credentials"]];
  const set = useApiMutation({
    mutationFn: async (file: File) => data(await api.PUT("/platform/v1/orgs/{org}/projects/{project}/avatar", { ...path, body: await toPictureUpload(file) })),
    invalidates,
    onSuccess: () => toast.success(t("project.settings.pictureSaved", "Picture saved")),
  });
  const remove = useApiMutation({
    mutationFn: async () => data(await api.DELETE("/platform/v1/orgs/{org}/projects/{project}/avatar", path)),
    invalidates,
    onSuccess: () => toast(t("project.settings.pictureRemoved", "Picture removed")),
  });
  return (
    <SettingsRow
      title={t("project.settings.picture", "Picture")}
      description={t("project.settings.pictureHint", "Shown beside the project's name, cropped to a square.")}
      control={
        <PictureControl
          name={name}
          src={src}
          kind="org"
          color={color}
          onPick={(f) => set.mutate(f)}
          onRemove={() => remove.mutate()}
          busy={set.isPending || remove.isPending}
          disabledReason={disabledReason}
        />
      }
    />
  );
}

function KeyLifetime({ org, project, days, archived }: { org: string; project: string; days: number | null; archived: boolean }) {
  const orgView = useQuery(orgQuery(org));
  const orgMax = orgView.data?.max_key_lifetime_days ?? null;
  const [draft, setDraft] = useState(days === null ? "" : String(days));
  const save = useApiMutation({
    mutationFn: async (next: number | null) =>
      data(
        await api.PUT("/platform/v1/orgs/{org}/projects/{project}/key-policy", { params: { path: { org, project } }, body: { max_key_lifetime_days: next } }),
      ),
    invalidates: [projectViewKey(org, project)],
    onSuccess: () => toast.success(t("project.settings.lifetimeSaved", "Key lifetime saved")),
  });
  const inherit = days === null;
  const value = Number(draft);
  const problem =
    draft && (!Number.isInteger(value) || value < 1)
      ? t("project.settings.wholeDays", "Enter whole days, at least 1.")
      : orgMax !== null && value > orgMax
        ? t("project.settings.orgAllowsAtMost", "The organization allows at most {days, plural, one {# day} other {# days}}.", { days: orgMax })
        : null;
  return (
    <Section
      spacing="settings"
      title={t("project.settings.keyLifetime", "Key lifetime")}
      description={t("project.settings.keyLifetimeHint", "The longest a new key here may live; existing keys keep theirs.")}
    >
      <SettingsGroup>
        <SettingsRow
          title={t("project.settings.useOrgLimit", "Use the organization's limit")}
          description={
            orgMax === null
              ? t("project.settings.orgNoLimit", "The organization sets no limit.")
              : t("project.settings.atMost", "At most {days, plural, one {# day} other {# days}}.", { days: orgMax })
          }
          control={
            <Switch
              aria-label={t("project.settings.useOrgLimit", "Use the organization's limit")}
              checked={inherit}
              disabled={archived}
              {...(archived ? { disabledReason: archivedReadOnly() } : {})}
              onCheckedChange={(on) => {
                const next = on ? null : (orgMax ?? 90);
                if (next !== null) setDraft(String(next));
                save.mutate(next);
              }}
            />
          }
        />
        {!inherit && (
          <SettingsRow
            title={t("project.settings.maxLifetime", "Maximum lifetime")}
            description={t("project.settings.maxLifetimeHint", "Keys created here can't expire later than this.")}
            control={
              <div className="flex items-center gap-8">
                <div className="w-160">
                  <NumberInput
                    aria-label={t("project.settings.maxKeyLifetime", "Maximum key lifetime")}
                    size="sm"
                    integer
                    value={draft}
                    onValueChange={setDraft}
                    disabled={archived}
                    min="1"
                    step="1"
                    unit={t("project.settings.days", "days")}
                  />
                </div>
                <Button
                  size="sm"
                  disabled={archived || !draft || !!problem || value === days}
                  {...(archived ? { disabledReason: archivedReadOnly() } : problem ? { disabledReason: problem } : {})}
                  loading={save.isPending}
                  onClick={() => save.mutate(value)}
                >
                  {common.save()}
                </Button>
              </div>
            }
          />
        )}
      </SettingsGroup>
    </Section>
  );
}

function ContentLogging({ org, project, canChange, archived }: { org: string; project: string; canChange: boolean; archived: boolean }) {
  const needs = useNeedsRight(org, project);
  const settings = useQuery(projectLogSettingsQuery(org, project));
  const toggle = useApiMutation({
    mutationFn: async (on: boolean) =>
      data(await api.PATCH("/platform/v1/orgs/{org}/projects/{project}/logs/settings", { params: { path: { org, project } }, body: { content_logging: on } })),
    invalidates: [projectViewKey(org, project), projectLogSettingsQuery(org, project).queryKey],
    onSuccess: (s) =>
      toast.success(
        s.content_logging ? t("project.settings.loggingOn", "Content logging turned on") : t("project.settings.loggingOff", "Content logging turned off"),
      ),
  });
  const media = useApiMutation({
    mutationFn: async (on: boolean) =>
      data(await api.PATCH("/platform/v1/orgs/{org}/projects/{project}/logs/settings", { params: { path: { org, project } }, body: { keep_media: on } })),
    invalidates: [projectLogSettingsQuery(org, project).queryKey],
    onSuccess: (s) =>
      toast.success(s.keep_media ? t("project.settings.mediaOn", "Media is kept from now on") : t("project.settings.mediaOff", "Media is no longer kept")),
  });
  const s = settings.data;
  const orgOff = !!s && s.content_logging && !s.effective_content_logging;
  const logged = !!s?.effective_content_logging;
  const orgMediaOff = logged && !!s?.keep_media && !s.effective_keep_media;
  return (
    <Section
      spacing="settings"
      title={t("project.settings.contentLogging", "Content logging")}
      description={t("project.settings.contentLoggingHint", "Whether request and reply bodies are kept with each request log entry.")}
    >
      <SettingsGroup>
        <SettingsRow
          title={t("project.settings.logContent", "Log request content")}
          description={
            orgOff
              ? t("project.settings.loggingOrgOff", "Off for the organization; it can't be turned on here.")
              : s?.effective_content_logging
                ? t("project.settings.loggingKept", "Bodies are kept for the organization's content retention.")
                : t("project.settings.loggingMetadata", "Only metadata is kept: timing, tokens, cost and errors.")
          }
          control={
            <Switch
              aria-label={t("project.settings.logContent", "Log request content")}
              checked={!!s?.effective_content_logging}
              disabled={!s || orgOff || !canChange || archived}
              {...(!canChange ? { disabledReason: needs("logs.content.manage") } : archived ? { disabledReason: archivedReadOnly() } : {})}
              onCheckedChange={(on) => toggle.mutate(on)}
            />
          }
        />
        <SettingsRow
          title={t("project.settings.keepMedia", "Keep media")}
          description={
            orgMediaOff
              ? t("project.settings.loggingOrgOff", "Off for the organization; it can't be turned on here.")
              : !logged
                ? t("project.settings.mediaNeedsContent", "Media is kept only where request content is logged.")
                : s?.effective_keep_media
                  ? t("project.settings.mediaKept", "Images, audio and files are kept with the bodies.")
                  : t("project.settings.mediaLeftOut", "Media is logged as its type and size only.")
          }
          control={
            <Switch
              aria-label={t("project.settings.keepMedia", "Keep media")}
              checked={!!s?.effective_keep_media}
              disabled={!logged || orgMediaOff || !canChange || archived}
              {...(!canChange ? { disabledReason: needs("logs.content.manage") } : archived ? { disabledReason: archivedReadOnly() } : {})}
              loading={media.isPending}
              onCheckedChange={(on) => media.mutate(on)}
            />
          }
        />
      </SettingsGroup>
    </Section>
  );
}

const archivedReadOnly = () => t("project.settings.archivedReadOnly", "An archived project can't change");

function ArchivedOn({ date }: { date: string }) {
  return (
    <Section spacing="settings" title={common.archive()}>
      <SettingsGroup>
        <SettingsRow
          title={t("project.settings.archivedTitle", "Archived")}
          description={t("project.settings.archivedHint", "Its keys and service accounts went with it; history is kept.")}
          control={<Text tone="secondary">{formatDate(date)}</Text>}
        />
      </SettingsGroup>
    </Section>
  );
}

function Archive({ org, project, name }: { org: string; project: string; name: string }) {
  const [open, setOpen] = useState(false);
  const button = (
    <Button variant="danger-secondary" size="sm" onClick={() => setOpen(true)}>
      {t("project.settings.archiveProject", "Archive project")}
    </Button>
  );
  return (
    <Section spacing="settings" title={common.archive()}>
      <SettingsGroup>
        <SettingsRow
          danger
          title={t("project.settings.archiveProject", "Archive project")}
          description={t("project.settings.archiveHint", "Its keys and service accounts go with it; history is kept.")}
          control={button}
        />
      </SettingsGroup>
      <DialogScope open={open}>
        <ArchiveDialog org={org} project={project} name={name} open={open} onOpenChange={setOpen} />
      </DialogScope>
    </Section>
  );
}

function ArchiveDialog({
  org,
  project,
  name,
  open,
  onOpenChange,
}: {
  org: string;
  project: string;
  name: string;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const navigate = useNavigate();
  const archive = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/orgs/{org}/projects/{project}/archive", { params: { path: { org, project } } })),
    invalidates: [projectListKey(org), ["orgs", org, "projects", project], ["me", "memberships"], ["session"]],
    onSuccess: () => {
      toast(t("project.settings.archived", "{name} archived", { name }));
      void navigate({ to: "/orgs/$org", params: { org } });
    },
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("project.settings.archiveTitle", "Archive {name}?", { name })}
      description={t("project.settings.archiveConfirmHint", "Its keys stop authenticating with the gateway; archiving is permanent, and history is kept.")}
      confirmLabel={t("project.settings.archiveProject", "Archive project")}
      confirmText={name}
      loading={archive.isPending}
      onConfirm={() => archive.mutateAsync()}
    />
  );
}
