import { createFileRoute } from "@tanstack/react-router";
import { keyFilter } from "~/api/queries/keys";
import { unlessShown } from "~/api/unless-shown";
import { modelTokensQuery } from "~/api/queries/model-tokens";
import { loadedProjectRights, useProjectRights } from "~/auth/rights";
import { sessionQuery } from "~/auth/session";
import { keyReads } from "~/features/project/keys/key-reads";
import { KeyBody } from "~/features/project/keys/key-sheet";
import { KeysPage, type KeysSearch } from "~/features/project/keys/keys-page";
import { ModelTokensPage } from "~/features/project/keys/model-tokens";
import { isKeySort } from "~/kaeso/key-sort";

const keysSearch = (s: Record<string, unknown>): KeysSearch => ({
  ...(typeof s.tokenEntry === "string" ? { tokenEntry: s.tokenEntry } : {}),
  ...(typeof s.key === "string" ? { key: s.key } : {}),
  ...(typeof s.owner === "string" ? { owner: s.owner } : {}),
  ...(s.scope === "archived" || s.scope === "all" ? { scope: s.scope } : {}),
  ...(isKeySort(s.sort) ? { sort: s.sort } : {}),
  ...(s.create === true || s.create === "true" ? { create: true } : {}),
});

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/keys")({
  validateSearch: keysSearch,
  loaderDeps: ({ search }) => {
    const { owner, scope, tokenEntry } = keysSearch(search);
    return { owner, archived: !!scope, tokens: !!tokenEntry };
  },
  loader: async ({ context, params, deps, cause, location }) => {
    const rights = loadedProjectRights(context.queryClient, params.org, params.project);
    if (deps.tokens && rights.has("keys.all.view")) {
      await Promise.all([ModelTokensPage.preload(), context.queryClient.prefetchQuery(modelTokensQuery(params.org, params.project))]);
      return;
    }
    if (keysSearch(location.search).key) KeyBody.preload();
    const session = await context.queryClient.ensureQueryData(sessionQuery);
    const keys = keyReads(params.org, params.project, rights, session.user.id).list(keyFilter(deps));
    await unlessShown(context.queryClient, cause, keys, keys.queryKey.slice(0, -1));
  },
  component: Keys,
});

function Keys() {
  const { org, project } = Route.useParams();
  const search = Route.useSearch({ select: keysSearch, structuralSharing: true });
  const everyones = useProjectRights(org, project).has("keys.all.view");
  if (search.tokenEntry && everyones) return <ModelTokensPage org={org} project={project} tokenId={search.tokenEntry} />;
  return <KeysPage org={org} project={project} search={search} />;
}
