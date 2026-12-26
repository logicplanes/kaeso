import { lazy, useEffect, useReducer } from "react";
import { AppFrame, AppSidebar, TooltipProvider } from "@logicplanes/kaeso-ui";
import { lazyModule, preload } from "@logicplanes/kaeso-ui/utils";
import { RecentSignInHost } from "~/auth/recent-sign-in";
import { SsoErrorHost } from "~/auth/sso-error-host";
import { ConsoleSidebar } from "./app-sidebar";
import type { Area } from "./areas";
import { CommandPaletteHost } from "./palette";
import { CreateActionProvider } from "./create-action";
import { CreateOrgHost } from "./create-org-host";
import { Late, sayPartIsMissing } from "~/shell/late";
import "./early-keys";
import { ViewAsHost } from "./view-as-host";
import { later } from "./use-phone";
import { WhatsNewHost } from "./whats-new-host";
import { ShownPage, ShownPlace } from "./shown-place";

// Under this the panel would leave the page less than the 768px it has always had, so it starts hidden.
const PANEL_FROM = 1080;

const listeners = () => import("./listeners");
// Asked once more when it fails, for the reason lazy-ready.tsx gives.
const ShellListeners = lazy(() => listeners().catch(listeners));
const settingsSidebar = lazyModule(() => import("./settings-sidebar"), { base: () => import.meta.url });

if (location.pathname.startsWith("/settings")) preload(settingsSidebar);

function SettingsPanelSlot({ area }: { area: Area }) {
  const [, arrived] = useReducer((n: number) => n + 1, 0);
  const loaded = settingsSidebar.current();
  useEffect(() => {
    // Each area's pages stand in it, so another area asks again.
    if (!loaded) settingsSidebar.load().then(arrived, sayPartIsMissing);
  }, [loaded, area]);
  return loaded ? <loaded.SettingsPanel area={area} /> : <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{undefined}</AppSidebar.Title>;
}

export function AppShell() {
  useEffect(() => {
    const timer = setTimeout(() => preload(settingsSidebar), later());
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
            <Late>
              <ShellListeners />
            </Late>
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
