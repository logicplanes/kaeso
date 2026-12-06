import { createFileRoute } from "@tanstack/react-router";
import { AppSignInPage } from "~/features/sign-in/app-sign-in-page";

export const Route = createFileRoute("/sign-in_/app")({ component: AppSignInPage });
