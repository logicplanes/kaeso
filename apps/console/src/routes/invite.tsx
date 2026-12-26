import { createFileRoute } from "@tanstack/react-router";
import { signInMethodsQuery } from "~/auth/sign-in-api";
import { InvitePage } from "~/features/public/invite-page";

export const Route = createFileRoute("/invite")({
  loader: ({ context }) => context.queryClient.prefetchQuery(signInMethodsQuery),
  component: InvitePage,
});
