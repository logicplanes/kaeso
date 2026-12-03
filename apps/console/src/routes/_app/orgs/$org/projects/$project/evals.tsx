import { createFileRoute } from "@tanstack/react-router";
import { EvalsPage, evalsSearch, type EvalsSearch } from "~/features/project/evals/evals-page";

// The search is read in the page's own chunk: a parser here would sit in the code every page loads.
export const Route = createFileRoute("/_app/orgs/$org/projects/$project/evals")({
  validateSearch: (s: Record<string, unknown>) => s as EvalsSearch,
  component: Evals,
});

function Evals() {
  const { org, project } = Route.useParams();
  return <EvalsPage org={org} project={project} search={evalsSearch(Route.useSearch())} />;
}
