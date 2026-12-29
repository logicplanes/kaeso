import { createFileRoute, redirect } from "@tanstack/react-router";
import { periodSearch, type PeriodSearch } from "~/format/period-search";

export const Route = createFileRoute("/_app/settings/orgs/$org/usage")({
  validateSearch: (s: Record<string, unknown>): PeriodSearch => periodSearch(s),
  beforeLoad: ({ params, search }) => {
    throw redirect({ to: "/orgs/$org/analytics", params: { org: params.org }, search, replace: true });
  },
});
