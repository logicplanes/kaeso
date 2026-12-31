import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrame, Badge, Button, DialogScope, Empty, Link, List, Text, icons } from "@logicplanes/kaeso-ui";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { promptsQuery } from "~/api/queries/prompts";
import { useProjectRights } from "~/auth/rights";
import { LoadFailed } from "~/features/org/load-failed";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";
import { ScopeTabs } from "~/kaeso/scope-tabs";
import { patchSearch, type SearchPatch } from "~/search";
import { usePageCreateAction } from "~/shell/create-action";
import { ProjectHeader } from "~/shell/project-header";
import { usePhone } from "~/shell/use-phone";
import { NewPromptDialog } from "./prompt-dialogs";
import { PromptSheet } from "./prompt-sheet";
import { labelText, versionName } from "./text";

export type PromptsSearch = { prompt?: string; scope?: "archived" | "all"; add?: boolean };

export function PromptsPage({ org, project, search }: { org: string; project: string; search: PromptsSearch }) {
  const navigate = useNavigate();
  const rights = useProjectRights(org, project);
  const scope = search.scope ?? "active";
  const prompts = useQuery(promptsQuery(org, project));
  const canAdd = rights.has("prompts.manage");
  const [adding, setAdding] = useState(!!search.add && canAdd);
  usePageCreateAction(canAdd ? { label: t("project.prompts.create", "Create prompt"), run: () => setAdding(true) } : null);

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
  const phone = usePhone();
  const items = list.map((p) => ({
    id: p.id,
    textValue: p.name,
    title: p.name,
    subtitle: p.description || t("project.prompts.noDescription", "No description"),
    meta: (!phone || p.labels.length > 0 || p.latest_version === 0) && (
      <span className="flex flex-wrap items-center justify-end gap-8">
        {p.labels.map((l) => (
          <Badge key={l.label} tone={l.label === "production" ? "info" : "neutral"}>
            {labelText(l)}
          </Badge>
        ))}
        {p.latest_version > 0 ? (
          !phone && (
            <Text variant="small" tone="secondary" tabular>
              {versionName(p.latest_version)}
            </Text>
          )
        ) : (
          <Badge tone="warning">{t("project.prompts.noVersions", "No versions")}</Badge>
        )}
      </span>
    ),
    date: phone && p.latest_version > 0 ? `${versionName(p.latest_version)}\u00a0· ${formatRelative(p.updated_at)}` : formatRelative(p.updated_at),
  }));

  // Not even an archived one, so there is nothing to choose between.
  const nothing = prompts.data?.length === 0;
  const bare = nothing || (prompts.isSuccess && list.length === 0 && scope !== "archived");
  const addButton = canAdd ? (
    <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setAdding(true)}>
      {t("project.prompts.create", "Create prompt")}
    </Button>
  ) : null;
  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("project.prompts.title", "Prompts")}
        path="prompts"
        tabs={
          !nothing && (
            <ScopeTabs label={t("project.prompts.title", "Prompts")} value={scope} onChange={(v) => setSearch({ scope: v === "active" ? undefined : v })} />
          )
        }
        actions={bare ? undefined : addButton}
      />
      <AppFrame.Body padding="list">
        {prompts.isError ? (
          <LoadFailed query={prompts} title={t("project.prompts.listFailed", "The prompts couldn't load")} size="md" />
        ) : (
          <List
            stackOnPhone
            aria-label={t("project.prompts.title", "Prompts")}
            items={items}
            loading={prompts.isPending}
            activeRowId={search.prompt}
            onOpen={(item) => setSearch({ prompt: item.id })}
            ghost={{ meta: 2 }}
            empty={
              scope === "archived" && !nothing ? (
                <Empty
                  icon={icons.prompt}
                  title={t("project.prompts.noneArchived", "No archived prompts")}
                  description={t("project.prompts.noneArchivedHint", "Archived prompts stay here with their versions; requests that name them are refused.")}
                />
              ) : (
                <Empty
                  icon={icons.prompt}
                  title={t("project.prompts.none", "No prompts yet")}
                  description={t("project.prompts.noneHint", "Keep your prompts here, versioned, and let apps name them instead of sending the text.")}
                  actions={
                    <>
                      {addButton}
                      <Link variant="action" href={docsPage("/console/prompts")} external>
                        {t("project.prompts.readAbout", "Read about prompts")}
                      </Link>
                    </>
                  }
                />
              )
            }
          />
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
