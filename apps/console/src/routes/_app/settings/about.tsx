import { createFileRoute } from "@tanstack/react-router";
import { AboutPage } from "~/features/account/about-page";

export const Route = createFileRoute("/_app/settings/about")({ component: AboutPage });
