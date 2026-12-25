import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import { LinkProvider, ThemeProvider } from "@logicplanes/kaeso-ui";
import { queryClient } from "./query";
import { createAppRouter, loadPageChunks } from "./router";
import { RouterLink } from "./shell/router-link";
import { AppToaster } from "./shell/toaster";
import { apply, load, resolve, storedChoice, translateRoutes } from "./i18n";
import { I18nProvider } from "./i18n/provider";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root");

// The shape index.html shows gives way to the first page that has its name, before it is painted, and in any case to the
// first one the router has drawn.
const drawn = () => {
  watch.disconnect();
  document.documentElement.removeAttribute("data-boot");
  document.getElementById("boot")?.remove();
};
const watch = new MutationObserver(() => void (root.querySelector("h1") && drawn()));
watch.observe(root, { childList: true, subtree: true });

const router = createAppRouter();
translateRoutes(router);
router.subscribe("onRendered", drawn);
void loadPageChunks(router, window.location.pathname);

void load(resolve(storedChoice())).then((initial) => {
  apply(initial);
  createRoot(root).render(
    <StrictMode>
      <QueryClientProvider client={queryClient}>
        <I18nProvider initial={initial}>
          <ThemeProvider>
            <LinkProvider component={RouterLink}>
              <RouterProvider router={router} />
            </LinkProvider>
            <AppToaster />
          </ThemeProvider>
        </I18nProvider>
      </QueryClientProvider>
    </StrictMode>,
  );
});
