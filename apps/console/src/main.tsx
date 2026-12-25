import { StrictMode, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import { QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import { LinkProvider, ThemeProvider } from "@logicplanes/kaeso-ui";
import { queryClient } from "./query";
import { createAppRouter, loadPageChunks, type AppRouter } from "./router";
import { RouterLink } from "./shell/router-link";
import { AppToaster } from "./shell/toaster";
import { apply, load, resolve, storedChoice, translateRoutes } from "./i18n";
import { I18nProvider } from "./i18n/provider";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root");

// A window of the app that draws its pages in tabs gets a router for each tab; a browser keeps one on its own history.
async function app(): Promise<{ router: AppRouter; routers: () => readonly AppRouter[]; view: ReactNode }> {
  // Read here rather than through shell/desktop.ts, whose chunk would then load with every page in a browser too.
  const shell = window.kaesoShell;
  if (shell?.tabs && typeof shell.post === "function") return (await import("./shell/tabs/start")).startWindowTabs(shell.tabs, shell.post);
  const router = createAppRouter();
  // The shape index.html shows gives way to the first page that has its name, before it is painted.
  const drawn = new MutationObserver(() => {
    if (!document.querySelector("#root h1")) return;
    drawn.disconnect();
    document.documentElement.removeAttribute("data-boot");
    document.getElementById("boot")?.remove();
  });
  drawn.observe(document.body, { childList: true, subtree: true });
  return { router, routers: () => [router], view: <RouterProvider router={router} /> };
}

const started = app().then((started) => {
  translateRoutes(started.routers);
  void loadPageChunks(started.router, window.location.pathname);
  return started;
});

void Promise.all([started, load(resolve(storedChoice()), started)]).then(([{ view }, initial]) => {
  apply(initial);
  createRoot(root).render(
    <StrictMode>
      <QueryClientProvider client={queryClient}>
        <I18nProvider initial={initial}>
          <ThemeProvider>
            <LinkProvider component={RouterLink}>{view}</LinkProvider>
            <AppToaster />
          </ThemeProvider>
        </I18nProvider>
      </QueryClientProvider>
    </StrictMode>,
  );
});
