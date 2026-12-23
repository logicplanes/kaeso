import { createFileRoute } from "@tanstack/react-router";
import { allKeysQuery, keyFilter } from "~/api/queries/keys";
import { modelTokensQuery } from "~/api/queries/model-tokens";
import { KeysPage, type KeysSearch } from "~/features/project/keys/keys-page";
import { ModelTokensPage } from "~/features/project/keys/model-tokens-page";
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
  loader: ({ context, params, deps, cause }) => {
    if (deps.tokens) {
      return context.queryClient.prefetchQuery(modelTokensQuery(params.org, params.project));
    }
    // A key's sheet shows its allowed networks, split from the page.
    void Promise.allSettled([import("~/kaeso/allowed-networks-section")]);
    const keys = context.queryClient.prefetchQuery(allKeysQuery(params.org, params.project, keyFilter(deps)));
    // A filter changed on the page leaves its header and the filter's focus where they are, over a loading list; another
    // project's page waits, since one without keys has other buttons.
    const { queryKey } = allKeysQuery(params.org, params.project);
    const shown = cause === "stay" && context.queryClient.getQueriesData({ queryKey: queryKey.slice(0, -1) }).some(([, list]) => list);
    return shown ? undefined : keys;
  },
  component: Keys,
});

function Keys() {
  const { org, project } = Route.useParams();
  const search = Route.useSearch({ select: keysSearch, structuralSharing: true });
  if (search.tokenEntry) return <ModelTokensPage org={org} project={project} tokenId={search.tokenEntry} />;
  return <KeysPage org={org} project={project} search={search} />;
}
