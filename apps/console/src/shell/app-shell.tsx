import { Suspense, lazy, useEffect, useState } from "react";
import { AppFrame, AppSidebar, TooltipProvider } from "@logicplanes/kaeso-ui";
import { RecentSignInHost } from "~/auth/recent-sign-in";
import { SsoErrorHost } from "~/auth/sso-error-host";
import { ConsoleSidebar } from "./app-sidebar";
import type { Area } from "./areas";
import { CommandPaletteHost } from "./palette";
import { CreateActionProvider } from "./create-action";
import { CreateOrgHost } from "./create-org-host";
import "./early-keys";
import { ViewAsHost } from "./view-as-host";
import { later } from "./use-phone";
import { WhatsNewHost } from "./whats-new-host";
import { ShownPage, ShownPlace } from "./shown-place";
import { loadSettingsSidebar, loadedSettingsSidebar } from "./settings-sidebar-load";

// Under this the panel would leave the page less than the 768px it has always had, so it starts hidden.
const PANEL_FROM = 1080;

const ShellListeners = lazy(() => import("./listeners"));

if (location.pathname.startsWith("/settings")) void loadSettingsSidebar();

function SettingsPanelSlot({ area }: { area: Area }) {
  const [loaded, setLoaded] = useState(loadedSettingsSidebar);
  useEffect(() => {
    if (!loaded) void loadSettingsSidebar().then(setLoaded);
  }, [loaded]);
  return loaded ? <loaded.SettingsPanel area={area} /> : <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{undefined}</AppSidebar.Title>;
}

export function AppShell() {
  useEffect(() => {
    const timer = setTimeout(() => void loadSettingsSidebar(), later());
    return () => clearTimeout(timer);
  }, []);
  return (
    <TooltipProvider>
      <ShownPlace>
        <CreateActionProvider>
          <AppSidebar.Provider storageKey="kaeso:sidebar" hideBelow={PANEL_FROM}>
            <AppFrame sidebar={<ConsoleSidebar settings={(area) => <SettingsPanelSlot area={area} />} />} wordmark={false} phoneScreen>
              <ViewAsHost />
              <ShownPage />
            </AppFrame>
            <Suspense fallback={null}>
              <ShellListeners />
            </Suspense>
          </AppSidebar.Provider>
          <CommandPaletteHost />
          <RecentSignInHost />
          <SsoErrorHost />
          <WhatsNewHost />
          <CreateOrgHost />
        </CreateActionProvider>
      </ShownPlace>
    </TooltipProvider>
  );
}
