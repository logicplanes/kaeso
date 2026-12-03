import { createFileRoute } from "@tanstack/react-router";
import { DatasetsPage, datasetsSearch } from "~/features/project/datasets/page";
import type { DatasetsSearch } from "~/features/project/datasets/datasets-page";

// The search is read in the route's own chunk: a parser here would sit in the code every page loads.
export const Route = createFileRoute("/_app/orgs/$org/projects/$project/datasets")({
  validateSearch: (s: Record<string, unknown>) => s as DatasetsSearch,
  component: Datasets,
});

function Datasets() {
  const { org, project } = Route.useParams();
  return <DatasetsPage org={org} project={project} search={datasetsSearch(Route.useSearch())} />;
}
