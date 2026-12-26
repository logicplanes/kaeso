import type { ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button, Empty } from "@logicplanes/kaeso-ui";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { allKeysQuery } from "~/api/queries/keys";
import { catalogueQuery } from "~/api/queries/models";
import { orgProjectsQuery } from "~/api/queries/projects";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { orgPath, projectPath } from "~/shell/pages";

function Step({ title, hint, action, href }: { title: string; hint: string; action: string; href: string }) {
  return (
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
  );
}

/** What a project without requests needs next: models, then a key, then, where there `never` was one, its first request. `children` stand in when nothing is left to do. */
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
  // Said only once nothing better is to come, so a step never takes the sentence's place a moment later.
  if (never === undefined || (rights.has("models.view") && models.isPending) || (seesKeys && keys.isPending)) return null;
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
  if (never && keys.data.length > 0 && rights.has("playground.use"))
    return (
      <Step
        title={t("project.home.firstRequest", "Send the first request")}
        hint={t("project.home.firstRequestHint", "Call Kaeso from your app with the key, or try a model in the playground.")}
        action={t("project.home.firstRequestAction", "Open playground")}
        href={`${base}/playground`}
      />
    );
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
  if (never === undefined || (rights.has("provider_credentials.view") && keys.isPending) || projects.isPending) return null;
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
