import { Suspense, lazy, useEffect, useState } from "react";
import { Outlet, useLocation } from "@tanstack/react-router";
import { AppFrame, Sidebar, TooltipProvider } from "@logicplanes/kaeso-ui";
import { RecentSignInHost } from "~/auth/recent-sign-in";
import { SsoErrorHost } from "~/auth/sso-error-host";
import { t } from "~/i18n";
import { AppSidebar, PlaceLead } from "./app-sidebar";
import { CommandPaletteHost } from "./palette";
import { CreateActionProvider } from "./create-action";
import { CreateOrgHost } from "./create-org-host";
import "./early-keys";
import { ViewAsHost } from "./view-as-host";
import { WhatsNewHost } from "./whats-new-host";
import { loadSettingsSidebar, loadedSettingsSidebar } from "./settings-sidebar-load";

const ShellListeners = lazy(() => import("./listeners"));

if (location.pathname.startsWith("/settings")) void loadSettingsSidebar();

function SettingsSidebarSlot() {
  const [loaded, setLoaded] = useState(loadedSettingsSidebar);
  useEffect(() => {
    if (!loaded) void loadSettingsSidebar().then(setLoaded);
  }, [loaded]);
  return loaded ? <loaded.SettingsSidebar /> : <Sidebar aria-label={t("common.settings", "Settings")} />;
}

export function AppShell() {
  const settings = useLocation({ select: (l) => l.pathname.startsWith("/settings") });
  useEffect(() => {
    const timer = setTimeout(() => void loadSettingsSidebar(), 1500);
    return () => clearTimeout(timer);
  }, []);
  return (
    <TooltipProvider>
      <CreateActionProvider>
        <Sidebar.Provider storageKey="kaeso:sidebar">
          <AppFrame sidebar={settings ? <SettingsSidebarSlot /> : <AppSidebar />} wordmark={false} phoneLead={<PlaceLead settings={settings} />}>
            <ViewAsHost />
            <Outlet />
          </AppFrame>
          <Suspense fallback={null}>
            <ShellListeners />
          </Suspense>
        </Sidebar.Provider>
        <CommandPaletteHost />
        <RecentSignInHost />
        <SsoErrorHost />
        <WhatsNewHost />
        <CreateOrgHost />
      </CreateActionProvider>
    </TooltipProvider>
  );
}
