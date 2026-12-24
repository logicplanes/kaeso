import { createRouter, type RouterHistory } from "@tanstack/react-router";
import { routeTree } from "./routeTree.gen";
import { queryClient } from "./query";
import { lazyPending } from "./shell/lazy-pending";

const RoutePending = lazyPending(() => import("./shell/route-pending").then((m) => m.RoutePending));

export function createAppRouter({ history }: { history?: RouterHistory } = {}) {
  return createRouter({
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
