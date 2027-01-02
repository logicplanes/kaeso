import { createFileRoute } from "@tanstack/react-router";
import { ServerSignInPage } from "~/features/sign-in/server-sign-in-page";

export const Route = createFileRoute("/sign-in_/server")({ component: ServerSignInPage });
