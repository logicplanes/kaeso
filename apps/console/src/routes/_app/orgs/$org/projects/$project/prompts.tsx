import { createFileRoute } from "@tanstack/react-router";
import { PromptsPage, promptsSearch } from "~/features/project/prompts/page";
import type { PromptsSearch } from "~/features/project/prompts/prompts-page";

// The search is read in the route's own chunk: a parser here would sit in the code every page loads.
export const Route = createFileRoute("/_app/orgs/$org/projects/$project/prompts")({
  validateSearch: (s: Record<string, unknown>) => s as PromptsSearch,
  component: Prompts,
});

function Prompts() {
  const { org, project } = Route.useParams();
  return <PromptsPage org={org} project={project} search={promptsSearch(Route.useSearch())} />;
}
