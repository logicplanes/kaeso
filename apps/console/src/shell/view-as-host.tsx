import { lazy } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { PROJECT_RIGHTS_KEY } from "~/auth/session";
import { setViewAs, useViewAs, type ViewAs } from "~/auth/view-as";
import { Late } from "~/shell/late";

const ViewAsBanner = lazy(() => import("./view-as-banner"));

export function useStartViewAs(): (view: ViewAs) => Promise<void> {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  return async (view) => {
    setViewAs(view);
    queryClient.removeQueries({ queryKey: PROJECT_RIGHTS_KEY });
    await queryClient.invalidateQueries();
    await navigate({ to: "/orgs/$org", params: { org: view.org } });
  };
}

export function ViewAsHost() {
  if (!useViewAs()) return null;
  return (
    <Late>
      <ViewAsBanner />
    </Late>
  );
}
