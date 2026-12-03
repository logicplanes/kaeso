import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrame, Badge, Button, DialogScope, Empty, Link, List, icons } from "@logicplanes/kaeso-ui";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { promptsQuery } from "~/api/queries/prompts";
import { useNeedsRight } from "~/auth/needs-right";
import { useProjectRights } from "~/auth/rights";
import { LoadFailed } from "~/features/org/load-failed";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";
import { ScopeTabs } from "~/kaeso/scope-tabs";
import { patchSearch, type SearchPatch } from "~/search";
import { usePageCreateAction } from "~/shell/create-action";
import { ProjectHeader } from "~/shell/project-header";
import { NewPromptDialog } from "./prompt-dialogs";
import { PromptSheet } from "./prompt-sheet";
import { labelText, versionName } from "./text";

export type PromptsSearch = { prompt?: string; scope?: "archived" | "all"; add?: boolean };

export const promptsSearch = (s: Record<string, unknown>): PromptsSearch => ({
  ...(typeof s.prompt === "string" ? { prompt: s.prompt } : {}),
  ...(s.scope === "archived" || s.scope === "all" ? { scope: s.scope } : {}),
  ...(s.add === true || s.add === "true" ? { add: true } : {}),
});

export function PromptsPage({ org, project, search }: { org: string; project: string; search: PromptsSearch }) {
  const navigate = useNavigate();
  const needs = useNeedsRight(org, project);
  const rights = useProjectRights(org, project);
  const scope = search.scope ?? "active";
  const prompts = useQuery(promptsQuery(org, project));
  const canAdd = rights.has("prompts.manage");
  const [adding, setAdding] = useState(!!search.add && canAdd);
  const reason = canAdd ? undefined : needs("prompts.manage");
  usePageCreateAction({ label: t("project.prompts.add", "New prompt"), run: () => setAdding(true), disabledReason: reason });

  const setSearch = (patch: SearchPatch<PromptsSearch>) => {
    void navigate({
      to: "/orgs/$org/projects/$project/prompts",
      params: { org, project },
      search: patchSearch(search, patch, ["add"]),
      replace: true,
    });
  };

  const list = useMemo(
    () =>
      [...(prompts.data ?? [])]
        .filter((p) => (scope === "active" ? !p.archived_at : scope === "archived" ? !!p.archived_at : true))
        .sort((a, b) => a.name.localeCompare(b.name)),
    [prompts.data, scope],
  );
  const items = list.map((p) => ({
    id: p.id,
    textValue: p.name,
    title: p.name,
    subtitle: p.description || t("project.prompts.noDescription", "No description"),
    meta: (
      <span className="flex flex-wrap items-center justify-end gap-8">
        {p.labels.map((l) => (
          <Badge key={l.label} tone={l.label === "production" ? "info" : "neutral"}>
            {labelText(l)}
          </Badge>
        ))}
        {p.latest_version > 0 ? <Badge>{versionName(p.latest_version)}</Badge> : <Badge tone="warning">{t("project.prompts.noVersions", "No versions")}</Badge>}
      </span>
    ),
    date: formatRelative(p.updated_at),
  }));

  const bare = prompts.isSuccess && list.length === 0 && scope !== "archived";
  const addButton = (size?: "sm") => (
    <Button
      {...(size ? { size } : {})}
      variant="primary"
      leadingIcon={icons.add}
      disabled={!canAdd}
      {...(reason ? { disabledReason: reason } : {})}
      onClick={() => setAdding(true)}
    >
      {t("project.prompts.add", "New prompt")}
    </Button>
  );
  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("project.prompts.title", "Prompts")}
        path="prompts"
        tabs={<ScopeTabs label={t("project.prompts.title", "Prompts")} value={scope} onChange={(v) => setSearch({ scope: v === "active" ? undefined : v })} />}
        actions={bare ? undefined : addButton("sm")}
      />
      <AppFrame.Body padding="list">
        {prompts.isPending ? (
          <List aria-label={t("project.prompts.title", "Prompts")} items={[]} loading />
        ) : prompts.isError ? (
          <LoadFailed query={prompts} title={t("project.prompts.listFailed", "The prompts couldn't load")} size="md" />
        ) : list.length === 0 && scope === "archived" ? (
          <Empty size="md" title={t("project.prompts.noneArchived", "No archived prompts")} />
        ) : list.length === 0 ? (
          <Empty
            icon={icons.stack}
            title={t("project.prompts.none", "No prompts yet")}
            description={t("project.prompts.noneHint", "Keep your prompts here, versioned, and let apps name them instead of sending the text.")}
            actions={
              <>
                {addButton()}
                <Link variant="action" href={docsPage("/console/prompts")} external>
                  {t("project.prompts.readAbout", "Read about prompts")}
                </Link>
              </>
            }
          />
        ) : (
          <List aria-label={t("project.prompts.title", "Prompts")} items={items} onOpen={(item) => setSearch({ prompt: item.id })} />
        )}
      </AppFrame.Body>
      <PromptSheet org={org} project={project} promptId={search.prompt} onClose={() => setSearch({ prompt: undefined })} />
      <DialogScope open={adding}>
        <NewPromptDialog
          org={org}
          project={project}
          open={adding}
          onClose={(created) => {
            setAdding(false);
            setSearch(created ? { prompt: created } : {});
          }}
        />
      </DialogScope>
    </>
  );
}
