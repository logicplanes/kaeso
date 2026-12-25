import "./shell/first-pop";
import { createRouter, lazyRouteComponent, type RouterHistory } from "@tanstack/react-router";
import { routeTree } from "./routeTree.gen";
import { queryClient } from "./query";
import { lazyPending } from "./shell/lazy-pending";

const NotFound = lazyRouteComponent(() => import("./shell/not-found"), "NotFound");
const RoutePending = lazyPending(() => import("./shell/route-pending").then((m) => m.RoutePending));

export function createAppRouter({ history }: { history?: RouterHistory } = {}) {
  return createRouter({
    routeTree,
    ...(history ? { history } : {}),
    context: { queryClient },
    defaultPreload: "intent",
    // Without one the router shows nothing on a first load, and the last page on a later one, for as long as a loader waits.
    defaultPendingComponent: RoutePending,
    defaultNotFoundComponent: NotFound,
    // In a small window a page's own shape answers a press almost at once; beside the sidebar the last page stays for a second.
    ...(window.matchMedia("(max-width: 1023px)").matches ? { defaultPendingMs: 150, defaultPendingMinMs: 0 } : {}),
    defaultPreloadStaleTime: 0,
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
