import { createFileRoute } from "@tanstack/react-router";
import { signInMethodsQuery } from "~/auth/sign-in-api";
import { PasswordResetPage } from "~/features/public/password-reset-page";

export const Route = createFileRoute("/auth/password-reset")({
  loader: ({ context }) => context.queryClient.prefetchQuery(signInMethodsQuery),
  component: PasswordResetPage,
});
