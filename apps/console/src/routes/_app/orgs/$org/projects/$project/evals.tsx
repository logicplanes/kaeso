import { createFileRoute } from "@tanstack/react-router";
import { EvalsViews } from "~/features/project/evals/page";
import type { EvalsViewsSearch } from "~/features/project/evals/views";

// The search is read in the page's own chunk: a parser here would sit in the code every page loads.
export const Route = createFileRoute("/_app/orgs/$org/projects/$project/evals")({
  validateSearch: (s: Record<string, unknown>) => s as EvalsViewsSearch,
  component: Evals,
});

function Evals() {
  const { org, project } = Route.useParams();
  return <EvalsViews org={org} project={project} search={Route.useSearch()} />;
}
