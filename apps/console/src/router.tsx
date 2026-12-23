import { createRouter, useRouterState, type RouterHistory } from "@tanstack/react-router";
import { routeTree } from "./routeTree.gen";
import { queryClient } from "./query";
import { PagePending } from "./shell/page-pending-load";
import { SessionPending } from "./shell/session-pending-load";

const inConsole = (matches: readonly { routeId: string }[]) => matches.some((m) => m.routeId === "/_app");

function RoutePending() {
  return useRouterState({ select: (s) => inConsole(s.matches) }) ? <PagePending /> : <SessionPending />;
}

// The loading page shows after a second; only a page that is slow by then asks for its code, so a quick one doesn't pay for it.
const SLOW_MS = 400;

export function createAppRouter({ history }: { history?: RouterHistory } = {}) {
  const router = createRouter({
    routeTree,
    ...(history ? { history } : {}),
    context: { queryClient },
    defaultPreload: "intent",
    // Without one the router shows nothing on a first load, and the last page on a later one, for as long as a loader waits.
    defaultPendingComponent: RoutePending,
    defaultPreloadStaleTime: 0,
    scrollRestoration: () => false,
    defaultRemountDeps: ({ params }) => params,
  });
  let slow: ReturnType<typeof setTimeout> | undefined;
  router.subscribe("onBeforeLoad", () => {
    clearTimeout(slow);
    slow = setTimeout(() => {
      if (router.state.status === "pending") (inConsole(router.state.matches) ? PagePending : SessionPending).preload().catch(() => undefined);
    }, SLOW_MS);
  });
  router.subscribe("onResolved", () => clearTimeout(slow));
  return router;
}

export type AppRouter = ReturnType<typeof createAppRouter>;

export function loadPageChunks(router: AppRouter, pathname: string): Promise<unknown> {
  const [branch] = router.getMatchedRoutes(pathname);
  return Promise.allSettled(branch.map((route) => router.loadRouteChunk(route)));
}

declare module "@tanstack/react-router" {
  interface Register {
    router: AppRouter;
  }
}
