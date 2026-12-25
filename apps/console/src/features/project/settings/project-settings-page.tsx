import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AlertDialog, Button, DialogScope, Input, NumberInput, SettingsGroup, SettingsRow, Section, Text } from "@logicplanes/kaeso-ui";
import { SettingsLoading, SettingsPage } from "~/shell/settings-page";
import { awaitingFirst } from "~/api/first-answer";
import { toast } from "~/shell/toast";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import {
  modelLifecycleQuery,
  projectLogSettingsQuery,
  projectResponseCacheQuery,
  projectSearchCapQuery,
  projectStoredResponsesQuery,
  projectUsageCostQuery,
} from "~/api/queries/project-settings";
import { projectGuardrailsQuery } from "~/api/queries/guardrails";
import { orgQuery } from "~/api/queries/orgs";
import { projectListKey, projectQuery, projectViewKey } from "~/api/queries/projects";
import { useApiMutation } from "~/auth/mutation";
import { PictureControl, toPictureUpload } from "~/kaeso/picture";
import { CopyValue, HintAndReason, SavedField, refusal, useDraft } from "~/kaeso/setting-controls";
import { useProjectColors } from "~/kaeso/project-picture";
import { GuardrailsSection } from "./guardrails-section";
import { ResponseCacheRows } from "./response-cache-rows";
import { RetriesRow } from "./retries-row";
import { StoredResponsesRow } from "./stored-responses-row";
import { SearchCapRow } from "./search-cap-row";
import { UsageCostRow } from "./usage-cost-row";
import { ModelLifecycleSection } from "./model-lifecycle-section";
import { useProjectRights } from "~/auth/rights";
import { useRequestLogs } from "~/auth/session";
import { useNeedsRight } from "~/auth/needs-right";
import { lazyReady } from "~/shell/lazy-ready";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { SavedSwitch } from "~/kaeso/saved-switch";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";

// Its code loads with the pages that show it, so its chunk isn't named in every page's first load (scripts/budget.mjs);
// the route starts it with the page's data, and this page's copy draws in the page's own frame once it's in.
const AllowedNetworks = lazyReady(() => import("~/kaeso/allowed-networks").then((m) => m.AllowedNetworks));
void Promise.allSettled([AllowedNetworks.preload()]);

export function ProjectSettingsPage({ org, project }: { org: string; project: string }) {
  const rights = useProjectRights(org, project);
  const requestLogs = useRequestLogs();
  const view = useQuery(projectQuery(org, project));
  const p = view.data;
  const keyLifetime = rights.has("security.key_policy.project.manage");
  // Drawn before their settings are in, switches flipped, and rows that depend on one pushed what is under them down. The
  // page waits for their first answers; they load beside the project.
  const [drawn, setDrawn] = useState(false);
  const settings = [
    useQuery({ ...orgQuery(org), enabled: keyLifetime }),
    useQuery(projectResponseCacheQuery(org, project)),
    useQuery(projectStoredResponsesQuery(org, project)),
    useQuery(projectUsageCostQuery(org, project)),
    useQuery(projectGuardrailsQuery(org, project)),
    useQuery({ ...projectLogSettingsQuery(org, project), enabled: requestLogs }),
    useQuery({ ...projectSearchCapQuery(org, project), enabled: rights.has("limits.view") }),
    useQuery({ ...modelLifecycleQuery(org, project), enabled: rights.has("models.view") }),
  ];
  const networks = rights.has("security.allowed_networks.project.manage");
  // One that fails or waits for the network doesn't hold the page, and once drawn it stays, with what is typed in it.
  const ready = !settings.some((q) => q.fetchStatus === "fetching" && q.failureCount === 0 && awaitingFirst(q));
  if (p && ready && !drawn) setDrawn(true);
  const keysTitle = t("shell.page.apiKeys", "API keys");
  return (
    <SettingsPage title={common.settings()} context={p?.name}>
      {!p || !(ready || drawn) ? (
        <SettingsLoading
          sections={[
            {
              title: common.project(),
              rows: [
                { title: t("project.settings.picture", "Picture"), control: "select" },
                { title: common.name(), control: "field" },
                { title: t("project.settings.id", "Project id"), control: "id" },
                { title: common.created(), control: "value" },
              ],
            },
            ...(keyLifetime || networks
              ? [
                  {
                    title: keysTitle,
                    rows: [
                      ...(keyLifetime
                        ? [
                            {
                              title: t("project.settings.useOrgLimit", "Use the organization's key lifetime"),
                              hint: t("project.settings.orgNoLimit", "The organization sets no limit."),
                              control: "switch" as const,
                            },
                          ]
                        : []),
                      ...(networks
                        ? [
                            {
                              title: t("kaeso.networks.title", "Allowed networks"),
                              hint: t("project.settings.networksEmpty", "The organization's networks apply."),
                              control: "button" as const,
                            },
                          ]
                        : []),
                    ],
                  },
                ]
              : []),
            ...(requestLogs
              ? [
                  {
                    title: contentLogging(),
                    rows: [
                      {
                        title: t("project.settings.logContent", "Log request content"),
                        hint: t("project.settings.loggingKept", "Bodies are kept for the organization's content retention."),
                        control: "switch" as const,
                      },
                      {
                        title: t("project.settings.keepMedia", "Keep media"),
                        hint: t("project.settings.mediaKept", "Images, audio and files are kept with the bodies."),
                        control: "switch" as const,
                      },
                    ],
                  },
                ]
              : []),
            {
              title: common.requests(),
              rows: [
                {
                  title: t("project.retries.title", "Retries"),
                  hint: t("project.retries.tryAgainHint", "After a dropped connection, a 5xx or an overload."),
                  control: "select",
                },
                {
                  title: t("project.responseCache.title", "Response cache"),
                  hint: t("project.responseCache.hint", "Answers repeated, non-streamed requests from storage."),
                  control: "switch",
                },
                {
                  title: t("project.storedResponses.title", "Stored responses"),
                  hint: t("project.storedResponses.hint", "Lets apps continue a response OpenAI keeps for 30 days."),
                  control: "switch",
                },
                {
                  title: t("project.usageCost.title", "Cost in replies"),
                  hint: t("project.usageCost.hint", "Adds usage.cost for keys whose owner may view costs."),
                  control: "switch",
                },
                ...(rights.has("limits.view")
                  ? [
                      {
                        title: t("project.searchCap.title", "Web searches under a spend budget"),
                        hint: t("project.searchCap.hint", "The cap per request when an app such as Codex sends none."),
                        control: "select" as const,
                      },
                    ]
                  : []),
              ],
            },
          ]}
        />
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
          {(keyLifetime || networks) && (
            <Section spacing="settings" title={keysTitle}>
              <SettingsGroup>
                {keyLifetime && <KeyLifetime org={org} project={project} days={p.max_key_lifetime_days ?? null} archived={!!p.archived_at} />}
                {networks && (
                  <AllowedNetworks
                    as="row"
                    networks={p.allowed_networks}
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
              </SettingsGroup>
            </Section>
          )}
          {requestLogs && <ContentLogging org={org} project={project} canChange={rights.has("logs.content.manage")} archived={!!p.archived_at} />}
          <Section spacing="settings" title={common.requests()}>
            <SettingsGroup>
              <RetriesRow org={org} project={project} retries={p.retries} canChange={rights.has("project.update")} archived={!!p.archived_at} />
              <ResponseCacheRows org={org} project={project} canChange={rights.has("project.update")} archived={!!p.archived_at} />
              <StoredResponsesRow org={org} project={project} canChange={rights.has("project.update")} archived={!!p.archived_at} />
              <UsageCostRow org={org} project={project} canChange={rights.has("project.update")} archived={!!p.archived_at} />
              {rights.has("limits.view") && <SearchCapRow org={org} project={project} canChange={rights.has("limits.manage")} archived={!!p.archived_at} />}
            </SettingsGroup>
          </Section>
          <GuardrailsSection org={org} project={project} />
          {rights.has("models.view") && (
            <ModelLifecycleSection org={org} project={project} canChange={rights.has("models.manage")} archived={!!p.archived_at} />
          )}
          {p.archived_at ? <ArchivedOn date={p.archived_at} /> : rights.has("project.archive") && <Archive org={org} project={project} name={p.name} />}
        </>
      )}
    </SettingsPage>
  );
}

const contentLogging = () => t("project.settings.contentLogging", "Content logging");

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
  const draft = useDraft(name);
  const rename = useApiMutation({
    mutationFn: async (next: string) =>
      data(await api.PATCH("/platform/v1/orgs/{org}/projects/{project}", { params: { path: { org, project } }, body: { name: next } })),
    invalidates: [projectListKey(org), projectViewKey(org, project), ["me", "memberships"], ["session"]],
    onSuccess: () => toast.success(t("project.settings.renamed", "Project renamed")),
  });
  const next = draft.value.trim();
  const locked = !canUpdate ? needs("project.update") : archived ? archivedReadOnly() : undefined;
  return (
    <Section spacing="settings" title={common.project()}>
      <SettingsGroup>
        <PictureRow org={org} project={project} name={name} src={src} disabledReason={locked} />
        <SettingsRow
          title={common.name()}
          description={locked}
          control={
            <SavedField
              changed={draft.changed}
              reason={next ? undefined : t("org.general.enterName", "Enter a name")}
              error={rename.variables === next ? refusal(rename.error) : undefined}
              saving={rename.isPending}
              saveLabel={t("project.settings.saveName", "Save project name")}
              onSave={() => {
                draft.edit(next);
                if (next !== name) rename.mutate(next);
              }}
              onReset={draft.reset}
            >
              <Input
                aria-label={t("project.settings.projectName", "Project name")}
                size="sm"
                value={draft.value}
                maxLength={100}
                disabled={!!locked}
                onChange={(e) => draft.edit(e.target.value)}
              />
            </SavedField>
          }
        />
        <SettingsRow
          title={t("project.settings.id", "Project id")}
          control={<CopyValue value={id} label={t("project.settings.copyId", "Copy project id")} />}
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
  const draft = useDraft(String(days ?? ""));
  const save = useApiMutation({
    mutationFn: async (next: number | null) =>
      data(
        await api.PUT("/platform/v1/orgs/{org}/projects/{project}/key-policy", { params: { path: { org, project } }, body: { max_key_lifetime_days: next } }),
      ),
    answers: projectQuery(org, project),
    invalidates: [projectViewKey(org, project)],
    onSuccess: () => toast.success(t("project.settings.lifetimeSaved", "Key lifetime saved")),
  });
  const inherit = days === null;
  const value = Number(draft.value);
  const problem =
    !Number.isInteger(value) || value < 1
      ? t("project.settings.wholeDays", "Enter whole days, at least 1.")
      : orgMax !== null && value > orgMax
        ? t("project.settings.orgAllowsAtMost", "The organization allows at most {days, plural, one {# day} other {# days}}.", { days: orgMax })
        : null;
  return (
    <>
      <SettingsRow
        title={t("project.settings.useOrgLimit", "Use the organization's key lifetime")}
        description={
          orgMax === null
            ? t("project.settings.orgNoLimit", "The organization sets no limit.")
            : t("project.settings.atMost", "At most {days, plural, one {# day} other {# days}}.", { days: orgMax })
        }
        control={
          <SavedSwitch
            aria-label={t("project.settings.useOrgLimit", "Use the organization's key lifetime")}
            checked={inherit}
            disabled={archived}
            {...(archived ? { disabledReason: archivedReadOnly() } : {})}
            save={(on) => {
              const next = on ? null : (orgMax ?? 90);
              draft.reset();
              return save.mutateAsync(next);
            }}
          />
        }
      />
      {!inherit && (
        <SettingsRow
          title={t("project.settings.maxLifetime", "Maximum lifetime")}
          description={
            <HintAndReason
              hint={t("project.settings.maxLifetimeHint", "New keys only; existing keys keep their expiry.")}
              reason={archived ? archivedReadOnly() : undefined}
            />
          }
          control={
            <SavedField
              number
              changed={draft.changed}
              reason={problem ?? undefined}
              error={save.variables === value ? refusal(save.error) : undefined}
              saving={save.isPending && draft.changed}
              saveLabel={t("project.settings.saveLifetime", "Save key lifetime")}
              onSave={() => {
                draft.edit(String(value));
                if (value !== days) save.mutate(value);
              }}
              onReset={draft.reset}
            >
              <NumberInput
                aria-label={t("project.settings.maxKeyLifetime", "Maximum key lifetime")}
                size="sm"
                integer
                value={draft.value}
                onValueChange={draft.edit}
                disabled={archived}
                min="1"
                step="1"
                unit={t("project.settings.days", "days")}
              />
            </SavedField>
          }
        />
      )}
    </>
  );
}

function ContentLogging({ org, project, canChange, archived }: { org: string; project: string; canChange: boolean; archived: boolean }) {
  const needs = useNeedsRight(org, project);
  const settings = useQuery(projectLogSettingsQuery(org, project));
  const toggle = useApiMutation({
    mutationFn: async (on: boolean) =>
      data(await api.PATCH("/platform/v1/orgs/{org}/projects/{project}/logs/settings", { params: { path: { org, project } }, body: { content_logging: on } })),
    answers: projectLogSettingsQuery(org, project),
    invalidates: [projectViewKey(org, project), projectLogSettingsQuery(org, project).queryKey],
    onSuccess: (s) =>
      toast.success(
        s.content_logging ? t("project.settings.loggingOn", "Content logging turned on") : t("project.settings.loggingOff", "Content logging turned off"),
      ),
  });
  const media = useApiMutation({
    mutationFn: async (on: boolean) =>
      data(await api.PATCH("/platform/v1/orgs/{org}/projects/{project}/logs/settings", { params: { path: { org, project } }, body: { keep_media: on } })),
    answers: projectLogSettingsQuery(org, project),
    invalidates: [projectLogSettingsQuery(org, project).queryKey],
    onSuccess: (s) =>
      toast.success(s.keep_media ? t("project.settings.mediaOn", "Media is kept from now on") : t("project.settings.mediaOff", "Media is no longer kept")),
  });
  const s = settings.data;
  const orgOff = !!s && s.content_logging && !s.effective_content_logging;
  const logged = !!s?.effective_content_logging;
  const orgMediaOff = logged && !!s?.keep_media && !s.effective_keep_media;
  return (
    <Section spacing="settings" title={contentLogging()}>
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
            <SavedSwitch
              aria-label={t("project.settings.logContent", "Log request content")}
              checked={!!s?.effective_content_logging}
              disabled={!s || orgOff || !canChange || archived}
              {...(!canChange ? { disabledReason: needs("logs.content.manage") } : archived ? { disabledReason: archivedReadOnly() } : {})}
              save={(on) => toggle.mutateAsync(on)}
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
            <SavedSwitch
              aria-label={t("project.settings.keepMedia", "Keep media")}
              checked={!!s?.effective_keep_media}
              disabled={!logged || orgMediaOff || !canChange || archived}
              {...(!canChange ? { disabledReason: needs("logs.content.manage") } : archived ? { disabledReason: archivedReadOnly() } : {})}
              save={(on) => media.mutateAsync(on)}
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
    <Section spacing="settings">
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
    <Button variant="danger-secondary" size="sm" aria-label={t("project.settings.archiveProject", "Archive project")} onClick={() => setOpen(true)}>
      {common.archive()}
    </Button>
  );
  return (
    <Section spacing="settings">
      <SettingsGroup>
        <SettingsRow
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
      title={t("project.settings.archiveTitle", "Archive project?")}
      description={tRich("project.settings.archiveConfirmHint", "The keys of {name} stop working at once. This can't be undone; the history stays.", {
        name: <Named>{name}</Named>,
      })}
      confirmLabel={t("project.settings.archiveProject", "Archive project")}
      confirmText={name}
      loading={archive.isPending}
      onConfirm={() => archive.mutateAsync()}
    />
  );
}
