import { createFileRoute } from "@tanstack/react-router";
import { ModelBody } from "~/features/project/models/model-sheet";
import type { Capability } from "@logicplanes/kaeso-ui";
import { inTime } from "~/api/in-time";
import { aliasesQuery, catalogueQuery, retiringQuery } from "~/api/queries/models";
import { ModelsPage, type ModelStatus, type ModelsSearch, type ModelsSort } from "~/features/project/models/models-page";

const CAPS = new Set<string>(["tools", "reasoning", "structuredOutput", "vision", "pdf"]);
const SORTS = new Set<string>(["price", "release"]);
const RETIRING_WAIT_MS = 400;
// Kept here, not imported from the page, so the route stays out of the page's chunk.
const STATUSES = new Set<string>(["unavailable", "deprecated", "delisted"] satisfies ModelStatus[]);

const modelsSearch = (s: Record<string, unknown>): ModelsSearch => ({
  ...(s.tab === "aliases" || s.tab === "retiring" || s.tab === "prices" ? { tab: s.tab } : {}),
  ...(typeof s.model === "string" ? { model: s.model } : {}),
  ...(typeof s.provider === "string" ? { provider: s.provider } : {}),
  ...(typeof s.cap === "string" && CAPS.has(s.cap) ? { cap: s.cap as Capability } : {}),
  ...(typeof s.status === "string" && STATUSES.has(s.status) ? { status: s.status as ModelStatus } : {}),
  ...(s.overridden === true || s.overridden === "true" ? { overridden: true } : {}),
  ...(typeof s.sort === "string" && SORTS.has(s.sort) ? { sort: s.sort as ModelsSort } : {}),
  ...(s.add === true || s.add === "true" ? { add: true } : {}),
  ...(typeof s.price === "string" ? { price: s.price } : {}),
  ...(typeof s.set === "string" ? { set: s.set } : {}),
});

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/models")({
  validateSearch: modelsSearch,
  // The tabs count the catalogue, the aliases and the retiring models, and the retiring warning sits above the list: all three
  // are in before the first frame, or the tabs widen and the list slides down when they arrive. The retiring ones get only a
  // moment more than the others: their callers are counted from the project's requests, which takes seconds where there are millions.
  loader: async ({ context: { queryClient }, params: { org, project }, location }) => {
    if (modelsSearch(location.search).model) ModelBody.preload();
    const retiring = inTime(queryClient, retiringQuery(org, project));
    await Promise.all([queryClient.prefetchQuery(catalogueQuery(org, project)), queryClient.prefetchQuery(aliasesQuery(org, project))]);
    await Promise.race([retiring, new Promise((resolve) => setTimeout(resolve, RETIRING_WAIT_MS))]);
  },
  component: Models,
});

function Models() {
  const { org, project } = Route.useParams();
  return <ModelsPage org={org} project={project} search={Route.useSearch({ select: modelsSearch, structuralSharing: true })} />;
}
