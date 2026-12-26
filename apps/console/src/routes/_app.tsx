import { createFileRoute, redirect } from "@tanstack/react-router";
import { isApiError } from "~/api/errors";
import { membershipsQuery, sessionQuery } from "~/auth/session-queries";
import { loadRouteGates } from "~/auth/route-gates-load";
import { forgetUserData } from "~/auth/user-data";
import { change, storedChoice } from "~/i18n";
import { AppShell } from "~/shell/app-shell";
import { GatewayUnreachable } from "~/shell/gateway-unreachable";

export const Route = createFileRoute("/_app")({
  beforeLoad: async ({ context, location }) => {
    loadRouteGates().catch(() => undefined);
    try {
      const memberships = context.queryClient.ensureQueryData(membershipsQuery);
      memberships.catch(() => undefined);
      const session = context.queryClient.getQueryState(sessionQuery.queryKey);
      // A failed fetch keeps the last session's data, which ensureQueryData would hand back as if still signed in.
      const ended = session?.status === "error" && isApiError(session.error) && session.error.type === "authentication";
      const { locale } = await (ended ? context.queryClient.fetchQuery({ ...sessionQuery, staleTime: 0 }) : context.queryClient.ensureQueryData(sessionQuery));
      // In a browser new to the console the account's language is known only now: drawn before its texts, the page would be there in
      // another one first, and then anew with all its data.
      if (locale !== storedChoice()) await change(locale);
      await memberships;
    } catch (error) {
      if (isApiError(error) && error.type === "authentication") {
        forgetUserData();
        throw redirect({ to: "/sign-in", search: { next: location.href } });
      }
      throw error;
    }
  },
  component: AppShell,
  errorComponent: GatewayUnreachable,
});
