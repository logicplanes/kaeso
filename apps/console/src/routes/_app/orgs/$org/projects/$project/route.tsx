import { createFileRoute } from "@tanstack/react-router";
import { loadRouteGates } from "~/auth/route-gates-load";
import { RouteError } from "~/shell/route-error";

export const Route = createFileRoute("/_app/orgs/$org/projects/$project")({
  beforeLoad: async (ctx) => (await loadRouteGates()).projectGate(ctx),
  errorComponent: RouteError,
});
