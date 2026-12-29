import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button, CodeBlock, sdkSnippets } from "@logicplanes/kaeso-ui";
import type { CatalogueModelView } from "~/api/generated/types";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { allKeysQuery } from "~/api/queries/keys";
import { catalogueQuery } from "~/api/queries/models";
import { orgProjectsQuery } from "~/api/queries/projects";
import { useModelApiOrigin } from "~/auth/addresses";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { orgPath, projectPath } from "~/shell/pages";

function Step({
  title,
  hint,
  action,
  href,
  children,
}: {
  title: string;
  hint: string;
  action?: string | undefined;
  href?: string | undefined;
  children?: ReactNode;
}) {
  return (
    <section className="flex min-w-0 flex-col items-start rounded-panel bg-fill-1 px-20 pt-18 pb-20" style={{ gridArea: "need" }}>
      <h2 className="text-metric text-pretty text-fg">{title}</h2>
      <p className="mt-8 text-body text-pretty text-fg-secondary">{hint}</p>
      {children && <div className="mt-16 min-h-0 w-full flex-1 overflow-y-auto">{children}</div>}
      {action && href && (
        <div className="mt-20">
          <Button {...(children ? {} : { variant: "primary" as const })} href={href}>
            {action}
          </Button>
        </div>
      )}
    </section>
  );
}

/** The model a first request asks: the first that answers in text, which is what the example sends. */
const firstModel = (models: readonly CatalogueModelView[]): string =>
  (models.find((m) => m.effective.output_modalities?.includes("text")) ?? models[0]!).model_id;

function FirstRequest({ models, playground }: { models: readonly CatalogueModelView[]; playground: string | undefined }) {
  const baseUrl = useModelApiOrigin();
  const model = firstModel(models);
  const command = sdkSnippets({ baseUrl, model }).find((s) => s.lang === "bash");
  return (
    <Step
      title={t("project.home.firstRequest", "Send the first request")}
      hint={t("project.home.firstRequestKeyHint", "Run this with your key in KAESO_API_KEY.")}
      action={t("project.home.firstRequestAction", "Open playground")}
      href={playground}
    >
      <CodeBlock className="max-w-full" lang="bash" code={command?.code} wrap="phone" />
    </Step>
  );
}

/** What a project that rests needs next: models, then a key, then, where there `never` was one, its first request. `children` stand where nothing is left to do. */
export function ProjectFirst({ org, project, never, children }: { org: string; project: string; never: boolean; children: ReactNode }) {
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
  if (!models.data?.length || !keys.data) return children;
  if (keys.data.length === 0)
    return rights.has("keys.own.create") || rights.has("keys.all.create") ? (
      <Step
        title={t("project.home.createKey", "Create an API key")}
        hint={t("project.home.createKeyHint", "Your app sends it with every request; it gets its own limits and logs.")}
        action={t("project.home.createKeyAction", "Create key")}
        href={`${base}/keys?create=true`}
      />
    ) : (
      children
    );
  return never ? <FirstRequest models={models.data} playground={rights.has("playground.use") ? `${base}/playground` : undefined} /> : children;
}

/** The same for an organization: a provider key, a project, then that project to go on in. */
export function OrgFirst({ org, never, children }: { org: string; never: boolean; children: ReactNode }) {
  const rights = useOrgRights(org);
  const seesKeys = rights.has("provider_credentials.view");
  const keys = useQuery({ ...orgCredentialsQuery(org), enabled: seesKeys });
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
  if (projects.data?.length === 0 && rights.has("projects.create"))
    return (
      <Step
        title={t("orgHome.firstProject", "Create the first project")}
        hint={t("orgHome.noProjectsYetHint", "A project holds the keys, models and limits of one app or team.")}
        action={t("orgHome.createProject", "Create project")}
        href={`${orgPath(org)}/projects?create=true`}
      />
    );
  if (never && first)
    return (
      <Step
        title={t("orgHome.readyForFirst", "Ready for the first request")}
        hint={t("orgHome.noRequestsYetHint", "A project gives an app its models and keys; its requests are counted here.")}
        action={t("orgHome.openProject", "Open {project}", { project: first.name })}
        href={projectPath(org, first.id)}
      />
    );
  return children;
}
