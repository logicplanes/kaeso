import { createFileRoute, redirect } from "@tanstack/react-router";
import { DesktopPage } from "~/features/account/desktop-page";
import { desktopShell } from "~/shell/desktop";

export const Route = createFileRoute("/_app/settings/account/desktop")({
  // A loader, not beforeLoad: the build splits loaders from the entry, so the bridge's code stays out of every first load.
  loader: () => {
    if (!desktopShell()) throw redirect({ to: "/settings/account", replace: true });
  },
  component: DesktopPage,
});
