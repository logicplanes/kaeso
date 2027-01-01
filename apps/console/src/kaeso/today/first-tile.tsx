import { useEffect, useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button, Skeleton } from "@logicplanes/kaeso-ui";
import type { CatalogueModelView } from "~/api/generated/types";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { catalogueQuery } from "~/api/queries/models";
import { orgProjectsQuery } from "~/api/queries/projects";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights } from "~/auth/session";
import { useKeyReads } from "~/features/project/keys/key-reads";
import { t } from "~/i18n";
import { Late } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";
import { Missing } from "~/shell/missing";
import { mayOpenKeys, orgPath, projectPath } from "~/shell/pages";

// Its code comes only where somebody may see it: most who open an overview are long past their first request.
const FirstExample = lazyReady(() => import("./first-example").then((m) => m.FirstExample));
let exampleCame = false;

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

function FirstRequest({ models, playground }: { models: readonly CatalogueModelView[]; playground: string | undefined }) {
  return (
    <Step
      title={t("project.home.firstRequest", "Send the first request")}
      hint={t("project.home.firstRequestKeyHint", "Run this with your key in KAESO_API_KEY.")}
      action={t("project.home.firstRequestAction", "Open playground")}
      href={playground}
    >
      <Late quiet fallback={<Skeleton className="h-120 w-full" />} failed={(again) => <Missing size="sm" again={again} />}>
        <FirstExample models={models} />
      </Late>
    </Step>
  );
}

/** What is to do first, or nothing once all of it is done; `waits` while that isn't known yet. */
interface First {
  step: ReactNode;
  waits: boolean;
}

// A question that failed once is asked again beside the board, which doesn't stay away for it.
export const waiting = (...asked: { isLoading: boolean; failureCount: number }[]) => asked.some((q) => q.isLoading && q.failureCount === 0);

const CODE_TYPE = '400 14px "Geist Mono Variable"';

const hasCodeType = () => !("fonts" in document) || document.fonts.check(CODE_TYPE);

/**
 * Whether the example can stand as it stays: its code is in, and its typeface, which breaks its lines elsewhere than the
 * device's own. Both are asked for while one `asks`.
 */
function useExample(asks: boolean): boolean {
  const [there, setThere] = useState(() => exampleCame && hasCodeType());
  useEffect(() => {
    if (!asks || there) return;
    let here = true;
    const done = () => here && setThere(true);
    const code = FirstExample.preload().then(() => void (exampleCame = true));
    void Promise.allSettled([code, hasCodeType() || document.fonts.load(CODE_TYPE)]).then(done);
    return () => {
      here = false;
    };
  }, [asks, there]);
  return there;
}

/** What a project that `rests` needs next: models, then a key, then, where there `never` was one, its first request. */
function useProjectFirst(org: string, project: string, rests: boolean, never: boolean): First {
  const rights = useProjectRights(org, project);
  const models = useQuery({ ...catalogueQuery(org, project), enabled: rests && rights.has("models.view") });
  const keys = useQuery({ ...useKeyReads(org, project).list(), enabled: rests && mayOpenKeys(rights) });
  const example = useExample(rests);
  const base = projectPath(org, project);
  const step = () => {
    if (models.data?.length === 0 && rights.has("models.manage"))
      return (
        <Step
          title={t("project.home.addModels", "Add the first models")}
          hint={t("project.home.addModelsHint", "Apps may call only the models their project lists.")}
          action={t("project.home.addModelsAction", "Add models")}
          href={`${base}/models?add=true`}
        />
      );
    if (!models.data?.length || !keys.data) return null;
    if (keys.data.length === 0)
      return rights.has("keys.own.create") || rights.has("keys.all.create") ? (
        <Step
          title={t("project.home.createKey", "Create an API key")}
          hint={t("project.home.createKeyHint", "Your app sends it with every request; it gets its own limits and logs.")}
          action={t("project.home.createKeyAction", "Create key")}
          href={`${base}/keys?create=true`}
        />
      ) : null;
    return never ? <FirstRequest models={models.data} playground={rights.has("playground.use") ? `${base}/playground` : undefined} /> : null;
  };
  return { step: rests ? step() : null, waits: rests && (waiting(models, keys) || (never && !example && !!models.data?.length && !!keys.data?.length)) };
}

/** The same for an organization: a provider key, a project, then that project to go on in. */
function useOrgFirst(org: string, rests: boolean, never: boolean): First {
  const rights = useOrgRights(org);
  const keys = useQuery({ ...orgCredentialsQuery(org), enabled: rests && rights.has("provider_credentials.view") });
  const projects = useQuery({ ...orgProjectsQuery(org, true), enabled: rests });
  const first = projects.data?.find((p) => !p.archived_at);
  const step = () => {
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
    return never && first ? (
      <Step
        title={t("orgHome.readyForFirst", "Ready for the first request")}
        hint={t("orgHome.noRequestsYetHint", "A project gives an app its models and keys; its requests are counted here.")}
        action={t("orgHome.openProject", "Open {project}", { project: first.name })}
        href={projectPath(org, first.id)}
      />
    ) : null;
  };
  return { step: rests ? step() : null, waits: rests && waiting(keys, projects) };
}

/** The first step of a project or an organization that `rests`: no request today, and nothing that waits for somebody. */
export function useFirst(org: string, project: string | undefined, rests: boolean, never: boolean): First {
  const inProject = useProjectFirst(org, project ?? "", rests && !!project, never);
  const inOrg = useOrgFirst(org, rests && !project, never);
  return project ? inProject : inOrg;
}
