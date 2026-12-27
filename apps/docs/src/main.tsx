import { createRoot, hydrateRoot } from "react-dom/client";
import { DocsApp } from "./app";
import { restoreStyles } from "./page/prerender-style";
import { keepEntries } from "./places";
import { createDocsRouter } from "./router";
import { listenForSearchKey, searchFromAddress } from "./shell/search-store";
import "./styles.css";

const address = (path: string) => path.replace(/\/+$/, "") || "/";

// Not a top-level await: the bundler would then split the frame into many chunks to keep the lazy parts from waiting on it.
async function start(root: HTMLElement, stopListening: () => void) {
  keepEntries();
  const router = createDocsRouter();
  await router.load();
  const app = <DocsApp router={router} />;
  // The build rendered this address into the page. A not-found page answers every other address, so it is drawn anew.
  if (root.dataset.path === undefined || address(root.dataset.path) !== address(location.pathname)) {
    createRoot(root).render(app);
    return;
  }
  // A page whose code can't load (an older copy of the site, cached) stays the readable page the build wrote; a search
  // that can't open mustn't take the keys either.
  if (router.state.matches.some((m) => m.status === "error")) {
    stopListening();
    return;
  }
  restoreStyles(root);
  // What the router's own hydration sets: the matches then render without the Suspense boundary the server didn't write.
  router.ssr = { manifest: undefined };
  hydrateRoot(root, app);
}

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root");
searchFromAddress();
// The page is on screen before React takes it over: ⌘K, and what is typed after it, count from now.
void start(root, listenForSearchKey());
