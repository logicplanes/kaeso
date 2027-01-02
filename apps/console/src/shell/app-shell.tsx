import { useEffect, useReducer } from "react";
import { useRouter } from "@tanstack/react-router";
import { AppFrame, AppSidebar, TooltipProvider } from "@logicplanes/kaeso-ui";
import { idleAfter, lazyModule, preload } from "@logicplanes/kaeso-ui/utils";
import { RecentSignInHost } from "~/auth/recent-sign-in";
import { SsoErrorHost } from "~/auth/sso-error-host";
import { ConsoleSidebar } from "./app-sidebar";
import { t } from "~/i18n";
import { CommandPaletteHost } from "./palette";
import { CreateActionProvider } from "./create-action";
import { CreateOrgHost } from "./create-org-host";
import { Late, sayPartIsMissing } from "~/shell/late";
import { lazyReady } from "~/shell/lazy-ready";
import "./early-keys";
import { fetched } from "./route-file";
import { lookForStill, stillAtTheLatest, wellAfterDrawn, whenDrawn, whenStill } from "./still";
import { ViewAsHost } from "./view-as-host";
import { later } from "./use-phone";
import { WhatsNewHost } from "./whats-new-host";
import { ShownPage, ShownPlace } from "./shown-place";

// Under this the panel would leave the page less than the 768px it has always had, so it starts hidden.
const PANEL_FROM = 1080;

// What waits for an idle browser waits for the first page too, which on a slow line comes long after the shell and needs all of it.
idleAfter(whenDrawn());

// Not with the listeners, which wait longer: Back may be pressed right after the first dialog opens, and must not lose a key that is shown once.
const BackClosesLayers = lazyReady(() =>
  whenDrawn()
    .then(() => import("./back-closes-layers"))
    .then((m) => m.default),
);
const ShellListeners = lazyReady(() =>
  whenStill()
    .then(() => import("./listeners"))
    .then((m) => m.default),
);
const settingsSidebar = lazyModule(() => fetched(() => import("./settings-sidebar")), { base: () => import.meta.url });

if (location.pathname.startsWith("/settings")) preload(settingsSidebar);

function SettingsPanelSlot() {
  const [, arrived] = useReducer((n: number) => n + 1, 0);
  const loaded = settingsSidebar.current();
  useEffect(() => {
    if (!loaded) settingsSidebar.load().then(arrived, sayPartIsMissing);
  }, [loaded]);
  return loaded ? <loaded.SettingsPanel /> : <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{t("common.settings", "Settings")}</AppSidebar.Title>;
}

/** The shell stands before its first page does. */
function useStill() {
  const router = useRouter();
  useEffect(() => {
    stillAtTheLatest();
    let end = router.state.status === "idle" ? lookForStill() : () => {};
    const off = router.subscribe("onRendered", () => {
      end();
      end = lookForStill();
    });
    return () => {
      off();
      end();
    };
  }, [router]);
}

export function AppShell() {
  useStill();
  useEffect(() => wellAfterDrawn(() => preload(settingsSidebar), later()), []);
  return (
    <TooltipProvider>
      <ShownPlace>
        <CreateActionProvider>
          <AppSidebar.Provider storageKey="kaeso:sidebar" hideBelow={PANEL_FROM}>
            <AppFrame sidebar={<ConsoleSidebar settings={<SettingsPanelSlot />} />} wordmark={false} phoneScreen>
              <ViewAsHost />
              <ShownPage />
            </AppFrame>
            <Late>
              <BackClosesLayers />
            </Late>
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
