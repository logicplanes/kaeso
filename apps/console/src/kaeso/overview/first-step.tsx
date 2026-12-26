import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button, CodeBlock, Empty, Skeleton, Text, sdkSnippets } from "@logicplanes/kaeso-ui";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { allKeysQuery } from "~/api/queries/keys";
import { catalogueQuery } from "~/api/queries/models";
import { orgProjectsQuery } from "~/api/queries/projects";
import type { CatalogueModelView } from "~/api/generated/types";
import { useModelApiOrigin } from "~/auth/addresses";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { orgPath, projectPath } from "~/shell/pages";

/** As tall as the chart whose place it takes, and taller where a step needs it. */
function ChartRoom({ children }: { children?: ReactNode }) {
  return (
    <div className="grid">
      <div aria-hidden className="invisible col-start-1 row-start-1">
        <Skeleton shape="chart" />
      </div>
      <div className="col-start-1 row-start-1 flex min-w-0 items-center justify-center">{children}</div>
    </div>
  );
}

function Step({ title, hint, action, href }: { title: string; hint: string; action: string; href: string }) {
  return (
    <ChartRoom>
      <Empty
        size="md"
        title={title}
        description={hint}
        actions={
          <Button variant="primary" href={href}>
            {action}
          </Button>
        }
      />
    </ChartRoom>
  );
}

/** The model a first request asks: the first that answers in text, which is what the example sends. */
const firstModel = (models: readonly CatalogueModelView[]): string | undefined =>
  (models.find((m) => m.effective.output_modalities?.includes("text")) ?? models[0])?.model_id;

function FirstRequest({ models, playground }: { models: readonly CatalogueModelView[]; playground: string | null }) {
  const baseUrl = useModelApiOrigin();
  const model = firstModel(models);
  const command = sdkSnippets({ baseUrl, ...(model ? { model } : {}) }).find((s) => s.lang === "bash");
  return (
    <ChartRoom>
      <div className="flex w-full max-w-800 flex-wrap text-left items-center gap-x-48 gap-y-16">
        <div className="flex flex-1 basis-240 flex-col items-start gap-16">
          <div className="flex flex-col gap-4">
            <Text as="h3" variant="title-sm">
              {t("project.home.firstRequest", "Send the first request")}
            </Text>
            <Text as="p" tone="secondary" className="text-pretty">
              {playground
                ? t("project.home.firstRequestHint", "Run this with your key in KAESO_API_KEY, or try a model in the playground.")
                : t("project.home.firstRequestKeyHint", "Run this with your key in KAESO_API_KEY.")}
            </Text>
          </div>
          {playground && <Button href={playground}>{t("project.home.firstRequestAction", "Open playground")}</Button>}
        </div>
        <CodeBlock className="min-w-0 max-w-full max-sm:w-full" lang="bash" code={command?.code} wrap="phone" />
      </div>
    </ChartRoom>
  );
}

/** What a project without requests needs next: models, then a key, then, where there `never` was one, its first request. `children`, the chart, stand in when nothing is left to do. */
export function ProjectStep({ org, project, never, children }: { org: string; project: string; never: boolean | undefined; children: ReactNode }) {
  const rights = useProjectRights(org, project);
  const seesKeys = rights.has("keys.all.view");
  const models = useQuery({ ...catalogueQuery(org, project), enabled: rights.has("models.view") });
  const keys = useQuery({ ...allKeysQuery(org, project), enabled: seesKeys });
  const base = projectPath(org, project);
  if (models.data?.length === 0 && rights.has("models.manage"))
    return (
      <Step
        title={t("project.home.addModels", "Add the first models")}
        hint={t("project.home.addModelsHint", "Apps may call only the models their project lists.")}
        action={t("project.home.addModelsAction", "Add models")}
        href={`${base}/models?add=true`}
      />
    );
  // The chart is drawn only once no step is to come, so none takes its place a moment later.
  if (never === undefined || (rights.has("models.view") && models.isPending) || (seesKeys && keys.isPending)) return <ChartRoom />;
  if (!models.data?.length || !keys.data) return children;
  if (keys.data.length === 0 && (rights.has("keys.own.create") || rights.has("keys.all.create")))
    return (
      <Step
        title={t("project.home.createKey", "Create an API key")}
        hint={t("project.home.createKeyHint", "Your app sends it with every request; it gets its own limits and logs.")}
        action={t("project.home.createKeyAction", "Create key")}
        href={`${base}/keys?create=true`}
      />
    );
  if (never && keys.data.length > 0) return <FirstRequest models={models.data} playground={rights.has("playground.use") ? `${base}/playground` : null} />;
  return children;
}

/** The same for an organization: a provider key, a project, then that project to go on in. */
export function OrgStep({ org, never, children }: { org: string; never: boolean | undefined; children: ReactNode }) {
  const rights = useOrgRights(org);
  const keys = useQuery({ ...orgCredentialsQuery(org), enabled: rights.has("provider_credentials.view") });
  const projects = useQuery(orgProjectsQuery(org, true));
  const first = projects.data?.find((p) => !p.archived_at);
  if (keys.data?.length === 0 && rights.has("provider_credentials.create"))
    return (
      <Step
        title={t("orgHome.firstProviderKey", "Add a provider key")}
        hint={t("orgHome.addProviderKeyHint", "Kaeso calls models with your own keys, so it needs one from a provider first.")}
        action={t("orgHome.addProviderKey", "Add provider key")}
        href={`${orgPath(org)}/providers?add=true`}
      />
    );
  if (never === undefined || (rights.has("provider_credentials.view") && keys.isPending) || projects.isPending) return <ChartRoom />;
  if (keys.data?.length && projects.data?.length === 0 && rights.has("projects.create"))
    return (
      <Step
        title={t("orgHome.firstProject", "Create the first project")}
        hint={t("orgHome.noProjectsYetHint", "A project holds the keys, models and limits of one app or team.")}
        action={t("orgHome.createProject", "Create project")}
        href={`${orgPath(org)}/projects?create=true`}
      />
    );
  if (never && keys.data?.length && first)
    return (
      <Step
        title={t("orgHome.noRequestsYet", "No requests yet")}
        hint={t("orgHome.noRequestsYetHint", "A project gives an app its models and keys; its requests are counted here.")}
        action={t("orgHome.openProject", "Open {project}", { project: first.name })}
        href={projectPath(org, first.id)}
      />
    );
  return children;
}
