import { createFileRoute } from "@tanstack/react-router";
import { allKeysQuery, keyFilter } from "~/api/queries/keys";
import { KeysPage, type KeysSearch } from "~/features/project/keys/keys-page";
import { isKeySort } from "~/kaeso/key-sort";

const keysSearch = (s: Record<string, unknown>): KeysSearch => ({
  ...(typeof s.key === "string" ? { key: s.key } : {}),
  ...(typeof s.owner === "string" ? { owner: s.owner } : {}),
  ...(s.scope === "archived" || s.scope === "all" ? { scope: s.scope } : {}),
  ...(isKeySort(s.sort) ? { sort: s.sort } : {}),
  ...(s.create === true || s.create === "true" ? { create: true } : {}),
});

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/keys")({
  validateSearch: keysSearch,
  loaderDeps: ({ search }) => {
    const { owner, scope } = keysSearch(search);
    return { owner, archived: !!scope };
  },
  loader: ({ context, params, deps }) => {
    // A key's sheet shows its allowed networks, split from the page.
    void Promise.allSettled([import("~/kaeso/allowed-networks-section")]);
    return context.queryClient.prefetchQuery(allKeysQuery(params.org, params.project, keyFilter(deps)));
  },
  component: Keys,
});

function Keys() {
  const { org, project } = Route.useParams();
  return <KeysPage org={org} project={project} search={Route.useSearch({ select: keysSearch, structuralSharing: true })} />;
}
