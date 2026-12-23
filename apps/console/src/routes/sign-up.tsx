import { createFileRoute } from "@tanstack/react-router";
import { signInMethodsQuery } from "~/auth/sign-in-api";
import { SignUpPage } from "~/features/public/sign-up-page";
import { SessionPending } from "~/shell/session-pending-load";

export const Route = createFileRoute("/sign-up")({
  // Whether the install takes sign-ups decides the whole page, so it is in before the first frame.
  loader: ({ context }) => context.queryClient.prefetchQuery(signInMethodsQuery),
  component: SignUpPage,
  pendingComponent: SessionPending,
});
