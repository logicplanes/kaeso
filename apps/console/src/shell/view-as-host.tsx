import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { PROJECT_RIGHTS_KEY } from "~/auth/session";
import { setViewAs, useViewAs, type ViewAs } from "~/auth/view-as";
import { Late } from "~/shell/late";
import { lazyReady } from "./lazy-ready";

const ViewAsBanner = lazyReady(() => import("./view-as-banner").then((m) => m.default));

function useChangeViewAs(): (view: ViewAs | null) => Promise<void> {
  const queryClient = useQueryClient();
  return (view) => {
    setViewAs(view);
    queryClient.removeQueries({ queryKey: PROJECT_RIGHTS_KEY });
    return queryClient.invalidateQueries();
  };
}

export function useStartViewAs(): (view: ViewAs) => Promise<void> {
  const change = useChangeViewAs();
  const navigate = useNavigate();
  return async (view) => {
    await change(view);
    await navigate({ to: "/orgs/$org", params: { org: view.org } });
  };
}

export function ViewAsHost() {
  const change = useChangeViewAs();
  if (!useViewAs()) return null;
  return (
    // Without the banner nobody would know whose view it is, nor how to leave it.
    <Late onFail={() => void change(null)}>
      <ViewAsBanner />
    </Late>
  );
}
