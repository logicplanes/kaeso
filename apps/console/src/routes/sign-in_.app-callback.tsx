import { createFileRoute } from "@tanstack/react-router";
import { AppCallbackPage } from "~/features/sign-in/app-callback-page";

export const Route = createFileRoute("/sign-in_/app-callback")({ component: AppCallbackPage });
