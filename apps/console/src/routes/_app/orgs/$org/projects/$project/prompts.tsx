import { createFileRoute } from "@tanstack/react-router";
import { PromptsPage, type PromptsSearch } from "~/features/project/prompts/prompts-page";

const promptsSearch = (s: Record<string, unknown>): PromptsSearch => ({
  ...(typeof s.prompt === "string" ? { prompt: s.prompt } : {}),
  ...(s.scope === "archived" || s.scope === "all" ? { scope: s.scope } : {}),
  ...(s.add === true || s.add === "true" ? { add: true } : {}),
});

export const Route = createFileRoute("/_app/orgs/$org/projects/$project/prompts")({
  validateSearch: promptsSearch,
  component: Prompts,
});

function Prompts() {
  const { org, project } = Route.useParams();
  return <PromptsPage org={org} project={project} search={Route.useSearch({ select: promptsSearch, structuralSharing: true })} />;
}
