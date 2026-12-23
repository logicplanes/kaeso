import { createFileRoute, redirect } from "@tanstack/react-router";
import { isApiError } from "~/api/errors";
import { membershipsQuery, sessionQuery } from "~/auth/session-queries";
import { loadRouteGates } from "~/auth/route-gates-load";
import { AppShell } from "~/shell/app-shell";
import { GatewayUnreachable } from "~/shell/gateway-unreachable";
import { PagePending } from "~/shell/page-pending-load";
import { SessionPending } from "~/shell/session-pending-load";

export const Route = createFileRoute("/_app")({
  beforeLoad: async ({ context, location }) => {
    loadRouteGates().catch(() => undefined);
    try {
      const memberships = context.queryClient.ensureQueryData(membershipsQuery);
      memberships.catch(() => undefined);
      const session = context.queryClient.getQueryState(sessionQuery.queryKey);
      // A failed fetch keeps the last session's data, which ensureQueryData would hand back as if still signed in.
      const ended = session?.status === "error" && isApiError(session.error) && session.error.type === "authentication";
      await (ended ? context.queryClient.fetchQuery({ ...sessionQuery, staleTime: 0 }) : context.queryClient.ensureQueryData(sessionQuery));
      await memberships;
      // In before a slow page needs it, and out of the way of the session every page waits for.
      void Promise.allSettled([PagePending.preload()]);
    } catch (error) {
      if (isApiError(error) && error.type === "authentication") {
        void import("~/auth/user-data").then((m) => m.forgetUserData());
        throw redirect({ to: "/sign-in", search: { next: location.href } });
      }
      throw error;
    }
  },
  component: AppShell,
  pendingComponent: SessionPending,
  errorComponent: GatewayUnreachable,
});
