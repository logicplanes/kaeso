import { createFileRoute, redirect } from "@tanstack/react-router";
import { DesktopPage } from "~/features/account/desktop-page";
import { desktopShell } from "~/shell/desktop";

export const Route = createFileRoute("/_app/settings/account/desktop")({
  beforeLoad: () => {
    if (!desktopShell()) throw redirect({ to: "/settings/account", replace: true });
  },
  component: DesktopPage,
});
