import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Badge, Banner, Button, CodeBlock, DialogScope, Empty, KeyValue, Section, Select, Sheet, Skeleton, Text, icons } from "@logicplanes/kaeso-ui";
import { formatDate, formatDuration, formatNumber, formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import { isApiError } from "~/api/errors";
import type { PromptRole, PromptVersionView, PromptView } from "~/api/generated/types";
import { promptQuery, promptUsageQuery, promptVersionsQuery, promptsKey } from "~/api/queries/prompts";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { useProjectRights } from "~/auth/rights";
import { LoadFailed } from "~/features/org/load-failed";
import { shownCost } from "~/format/currency";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { toast } from "~/shell/toast";
import { usePartyName } from "../keys/party";
import { ArchivePromptDialog, LabelDialog, NewVersionDialog } from "./prompt-dialogs";
import { labelText, versionName } from "./text";

export function PromptSheet({ org, project, promptId, onClose }: { org: string; project: string; promptId: string | undefined; onClose: () => void }) {
  const prompt = useQuery({ ...promptQuery(org, project, promptId ?? ""), enabled: !!promptId });
  return (
    <Sheet open={!!promptId} onOpenChange={(o) => !o && onClose()} modal={false} size="md" title={prompt.data?.name ?? t("project.prompts.one", "Prompt")}>
      {promptId && <PromptBody key={promptId} org={org} project={project} promptId={promptId} onClose={onClose} />}
    </Sheet>
  );
}

type Open = "version" | "label" | "archive" | undefined;

function PromptBody({ org, project, promptId, onClose }: { org: string; project: string; promptId: string; onClose: () => void }) {
  const needs = useNeedsRight(org, project);
  const rights = useProjectRights(org, project);
  const prompt = useQuery(promptQuery(org, project, promptId));
  const versions = useQuery(promptVersionsQuery(org, project, promptId));
  const [picked, setPicked] = useState<number | undefined>(undefined);
  const [open, setOpen] = useState<Open>(undefined);
  const removeLabel = useApiMutation({
    mutationFn: async (label: string) =>
      data(
        await api.DELETE("/platform/v1/orgs/{org}/projects/{project}/prompts/{prompt}/labels/{label}", {
          params: { path: { org, project, prompt: promptId, label } },
        }),
      ),
    invalidates: [promptsKey(org, project)],
    onSuccess: (_, label) => toast(t("project.prompts.labelRemoved", "Label {label} removed", { label })),
  });

  if (prompt.isPending) return <Skeleton announce shape="fields" />;
  if (prompt.isError) {
    return isApiError(prompt.error) && prompt.error.type === "not_found" ? (
      <Empty
        size="md"
        icon={icons.search}
        title={t("project.prompts.notFound", "This prompt doesn't exist or was removed.")}
        actions={<Button onClick={onClose}>{t("project.prompts.back", "Back to prompts")}</Button>}
      />
    ) : (
      <LoadFailed size="md" query={prompt} title={t("project.prompts.loadFailed", "Couldn't load this prompt.")} />
    );
  }
  const p = prompt.data;
  const archived = !!p.archived_at;
  const canManage = rights.has("prompts.manage") && !archived;
  const reason = archived ? t("project.prompts.archivedReadOnly", "Archived prompts can't change") : canManage ? undefined : needs("prompts.manage");
  const production = p.labels.find((l) => l.label === "production")?.version;
  const shown = picked ?? production ?? p.latest_version;
  const version = versions.data?.find((v) => v.version === shown);

  return (
    <div className="flex flex-col gap-24">
      {archived && p.archived_at && (
        <Banner tone="neutral">
          {t("project.prompts.archivedOn", "Archived {date}. Requests that name it are refused; its versions stay.", { date: formatDate(p.archived_at) })}
        </Banner>
      )}
      <KeyValue
        items={[
          { label: common.name(), value: p.name, mono: true, copy: p.name },
          { label: t("project.prompts.description", "Description"), value: p.description || t("project.prompts.noDescription", "No description"), wrap: true },
          { label: t("project.prompts.id", "Id"), value: p.id, mono: true, copy: p.id },
          {
            label: t("project.prompts.labels", "Labels"),
            wrap: true,
            value:
              p.labels.length === 0 ? (
                t("project.prompts.noLabels", "No labels; requests must name a version")
              ) : (
                <span className="flex flex-wrap items-center gap-8">
                  {p.labels.map((l) => (
                    <Badge key={l.label} tone={l.label === "production" ? "info" : "neutral"}>
                      {labelText(l)}
                    </Badge>
                  ))}
                </span>
              ),
          },
        ]}
      />
      <Section
        title={t("project.prompts.versions", "Versions")}
        spacing="none"
        actions={
          <Button
            size="sm"
            variant="primary"
            leadingIcon={icons.add}
            disabled={!!reason}
            {...(reason ? { disabledReason: reason } : {})}
            onClick={() => setOpen("version")}
          >
            {t("project.prompts.newVersionButton", "New version")}
          </Button>
        }
      >
        {p.latest_version === 0 ? (
          <Text tone="secondary">{t("project.prompts.noVersionsYet", "No versions yet; add the first one.")}</Text>
        ) : versions.isPending ? (
          <Skeleton announce shape="fields" />
        ) : versions.isError ? (
          <LoadFailed size="sm" query={versions} title={t("project.prompts.versionsFailed", "The versions couldn't load")} />
        ) : (
          <div className="flex flex-col gap-16">
            <Select
              label={t("project.prompts.version", "Version")}
              options={versions.data.map((v) => ({
                value: String(v.version),
                label: [versionName(v.version), ...v.labels, v.note].filter(Boolean).join(" · "),
              }))}
              value={String(shown)}
              onValueChange={(v) => setPicked(Number(v))}
              fullWidth
            />
            {version && (
              <VersionDetails
                org={org}
                project={project}
                prompt={p}
                version={version}
                canManage={canManage}
                reason={reason}
                onLabel={() => setOpen("label")}
                removeLabel={(label) => removeLabel.mutate(label)}
              />
            )}
          </div>
        )}
      </Section>
      <Usage org={org} project={project} prompt={p} />
      <Section title={t("project.prompts.use", "Use it in a request")} spacing="none">
        <Text tone="secondary">
          {t("project.prompts.useHint", "Send these headers with any model request; Responses apps may name it in `prompt` instead.")}
        </Text>
        <CodeBlock
          lang="bash"
          wrap="phone"
          code={[
            `kaeso-prompt: ${p.name}`,
            `kaeso-prompt-variables: ${JSON.stringify(Object.fromEntries((version?.variables ?? []).map((v) => [v.name, v.default ?? "…"])))}`,
          ].join("\n")}
        />
      </Section>
      {!archived && (
        <div>
          <Button
            variant="danger"
            leadingIcon={icons.delete}
            disabled={!canManage}
            {...(reason ? { disabledReason: reason } : {})}
            onClick={() => setOpen("archive")}
          >
            {t("project.prompts.archive", "Archive prompt")}
          </Button>
        </div>
      )}
      <DialogScope open={open === "version"}>
        <NewVersionDialog
          org={org}
          project={project}
          prompt={p}
          from={version}
          open={open === "version"}
          onClose={(added) => {
            setOpen(undefined);
            if (added) setPicked(added);
          }}
        />
      </DialogScope>
      <DialogScope open={open === "label"}>
        <LabelDialog org={org} project={project} prompt={p} version={shown} open={open === "label"} onClose={() => setOpen(undefined)} />
      </DialogScope>
      <DialogScope open={open === "archive"}>
        <ArchivePromptDialog org={org} project={project} prompt={p} open={open === "archive"} onClose={() => setOpen(undefined)} />
      </DialogScope>
    </div>
  );
}

function VersionDetails({
  org,
  project,
  prompt,
  version,
  canManage,
  reason,
  onLabel,
  removeLabel,
}: {
  org: string;
  project: string;
  prompt: PromptView;
  version: PromptVersionView;
  canManage: boolean;
  reason: string | undefined;
  onLabel: () => void;
  removeLabel: (label: string) => void;
}) {
  const partyName = usePartyName(org, project);
  const s = version.settings;
  const settings = [
    s.model && { label: common.model(), value: s.model, mono: true },
    s.temperature != null && { label: t("project.prompts.temperature", "Temperature"), value: formatNumber(s.temperature) },
    s.top_p != null && { label: t("project.prompts.topP", "Nucleus sampling (top P)"), value: formatNumber(s.top_p) },
    s.max_output_tokens != null && { label: t("project.prompts.maxTokens", "Maximum output tokens"), value: formatNumber(s.max_output_tokens) },
    s.reasoning_effort && { label: t("project.prompts.effort", "Reasoning effort"), value: s.reasoning_effort },
  ].filter((x) => !!x);
  return (
    <div className="flex flex-col gap-16">
      <KeyValue
        items={[
          ...version.messages.map((m, i) => ({
            label: t("project.prompts.messageOf", "{role} · {n}", { role: roleName(m.role), n: i + 1 }),
            value: m.content,
            wrap: true,
            span: "row" as const,
          })),
          ...version.variables.map((v) => ({
            label: `{{${v.name}}}`,
            value: v.default ?? t("project.prompts.required", "Every request gives a value"),
            wrap: true,
          })),
          ...settings,
          {
            label: t("project.prompts.addedLabel", "Added"),
            value: t("project.prompts.addedBy", "{when} by {who}", {
              when: formatRelative(version.created_at),
              who: version.created_by ? partyName({ kind: "user", id: version.created_by }) : t("project.prompts.aKey", "a key"),
            }),
            wrap: true,
          },
          ...(version.note ? [{ label: t("project.prompts.note", "What changed"), value: version.note, wrap: true }] : []),
          ...version.labels.map((label) => ({
            label: t("project.prompts.label", "Label"),
            value: label,
            mono: true,
            ...(canManage
              ? {
                  action: (
                    <Button
                      size="xs"
                      variant="ghost"
                      icon={icons.delete}
                      aria-label={t("project.prompts.removeLabel", "Remove the label {label}", { label })}
                      onClick={() => removeLabel(label)}
                    />
                  ),
                }
              : {}),
          })),
        ]}
      />
      <div>
        <Button size="sm" disabled={!canManage} {...(reason ? { disabledReason: reason } : {})} onClick={onLabel}>
          {t("project.prompts.labelButton", "Label {version}", { version: versionName(version.version) })}
        </Button>
      </div>
      {prompt.latest_version > version.version && (
        <Text variant="small" tone="secondary">
          {t("project.prompts.newer", "A newer version exists: {version}.", { version: versionName(prompt.latest_version) })}
        </Text>
      )}
    </div>
  );
}

const roleName = (r: PromptRole): string =>
  ({
    system: () => t("project.prompts.roleSystem", "System"),
    user: () => t("project.prompts.roleUser", "User"),
    assistant: () => t("project.prompts.roleAssistant", "Assistant"),
  })[r]();

function Usage({ org, project, prompt }: { org: string; project: string; prompt: PromptView }) {
  const usage = useQuery(promptUsageQuery(org, project, prompt.id));
  return (
    <Section title={t("project.prompts.usage", "Usage, last 30 days")} spacing="none">
      {usage.isPending ? (
        <Skeleton announce shape="fields" />
      ) : usage.isError ? (
        <LoadFailed size="sm" query={usage} title={t("project.prompts.usageFailed", "The usage couldn't load")} />
      ) : usage.data.versions.length === 0 ? (
        <Text tone="secondary">{t("project.prompts.unused", "No request used it in the last 30 days.")}</Text>
      ) : (
        <KeyValue
          items={usage.data.versions.map((v) => {
            const { money, amount } = shownCost(v);
            const parts = [
              t("project.prompts.requests", "{count, plural, one {# request} other {# requests}}", { count: v.requests }),
              ...(v.failed > 0 ? [t("project.prompts.failed", "{count} failed", { count: formatNumber(v.failed) })] : []),
              money.period(amount),
              ...(v.mean_duration_ms != null
                ? [t("project.prompts.meanDuration", "{duration} on average", { duration: formatDuration(v.mean_duration_ms) })]
                : []),
              ...v.feedback.map((f) =>
                t("project.prompts.score", "{name} {mean} ({count})", {
                  name: f.name,
                  mean: formatNumber(f.mean, { maximumFractionDigits: 2 }),
                  count: formatNumber(f.count),
                }),
              ),
            ];
            return { label: versionName(v.version), value: parts.join(" · "), wrap: true };
          })}
        />
      )}
    </Section>
  );
}
