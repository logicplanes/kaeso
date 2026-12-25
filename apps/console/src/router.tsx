import "./shell/first-pop";
import { isPhone } from "@logicplanes/kaeso-ui/utils";
import { createRouter } from "@tanstack/react-router";
import { routeTree } from "./routeTree.gen";
import { queryClient } from "./query";
import { lazyRouteComponent } from "./shell/route-file";
import { RoutePending } from "./shell/route-pending-load";

const NotFound = lazyRouteComponent(() => import("./shell/not-found"), "NotFound");

export function createAppRouter() {
  return createRouter({
    routeTree,
    context: { queryClient },
    defaultPreload: "intent",
    // Without one the router shows nothing on a first load, and the last page on a later one, for as long as a loader waits.
    defaultPendingComponent: RoutePending,
    defaultNotFoundComponent: NotFound,
    // The next page's shape comes only when that page takes long enough for the shape to be seen, and gives way as soon as the
    // page is there. On a phone its name comes earlier, for no sidebar marks what was pressed; the bars wait there too.
    defaultPendingMs: isPhone() ? 150 : 450,
    defaultPendingMinMs: 0,
    defaultPreloadStaleTime: 0,
    defaultRemountDeps: ({ params }) => params,
  });
}

type AppRouter = ReturnType<typeof createAppRouter>;

export function loadPageChunks(router: AppRouter, pathname: string): Promise<unknown> {
  const [branch] = router.getMatchedRoutes(pathname);
  return Promise.allSettled(branch.map((route) => router.loadRouteChunk(route)));
}

declare module "@tanstack/react-router" {
  interface Register {
    router: AppRouter;
  }
}
