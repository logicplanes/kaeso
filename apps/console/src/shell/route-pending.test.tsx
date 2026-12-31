import { Suspense, use } from "react";
import { act, render, screen, waitFor } from "@testing-library/react";
import { createMemoryHistory, createRootRoute, createRoute, createRouter, RouterProvider } from "@tanstack/react-router";
import { expect, it, onTestFinished, vi } from "vitest";
import { sessionQuery } from "~/auth/session-queries";
import { queryClient } from "~/query";
import { whoAmI } from "~/test/fixtures";
import { endsWithItsTest } from "~/test/render";
import { lazyPending } from "./lazy-pending";
import { RoutePending } from "./route-pending";
import { PagePending, RoutePending as Loading } from "./route-pending-load";

type View = typeof RoutePending;

/** Opens the console with something that waits above every route, where the router shows its frame outside each match and outside its error boundary. */
async function open(frame: () => Promise<View>) {
  vi.spyOn(console, "error").mockImplementation(() => {});
  let arrive = () => {};
  const data = new Promise<string>((resolve) => (arrive = () => resolve("Limits")));
  const Page = () => <h1>{use(data)}</h1>;
  const root = createRootRoute({ component: Page, wrapInSuspense: false });
  const router = createRouter({
    routeTree: root,
    history: createMemoryHistory({ initialEntries: ["/"] }),
    defaultPendingComponent: lazyPending(frame),
  });
  endsWithItsTest(router);
  const settle = () => act(() => new Promise((resolve) => setTimeout(resolve, 30)));
  render(<RouterProvider router={router} />);
  await settle();
  const before = document.body.textContent;
  arrive();
  await settle();
  return before;
}

it("shows a frame before there is a match, then the page", async () => {
  expect(await open(() => Promise.resolve(RoutePending))).toContain("Opening Kaeso…");
  expect(screen.getByRole("heading", { name: "Limits" })).toBeInTheDocument();
});

it("leaves the outline that stands there already, and only says that the console opens", async () => {
  document.documentElement.dataset["boot"] = "list";
  onTestFinished(() => document.documentElement.removeAttribute("data-boot"));
  let said: string | null = null;
  const shown = open(() => Promise.resolve(RoutePending));
  await waitFor(() => expect((said = screen.getByRole("status").textContent)).toBe("Opening Kaeso…"));
  expect(screen.getByRole("status")).toHaveClass("sr-only");
  expect(await shown).toBe(said);
});

it.each<[string, () => Promise<View>]>([
  [
    "fails",
    () =>
      Promise.resolve(() => {
        throw new Error("The frame failed.");
      }),
  ],
  ["can't be loaded", () => Promise.reject(new Error("The file is gone."))],
  ["never arrives", () => new Promise(() => {})],
])("shows the page after a frame that %s", async (_, frame) => {
  await open(frame);
  expect(screen.getByRole("heading", { name: "Limits" })).toBeInTheDocument();
});

it("fetches the page's shape once the console is about to stand without the page: when it is known who is signed in, and not for a page that comes in time", async () => {
  vi.useFakeTimers();
  const fetched = vi.spyOn(PagePending, "preload").mockResolvedValue();
  onTestFinished(() => {
    vi.useRealTimers();
    fetched.mockRestore();
    queryClient.clear();
  });
  const waiting = () =>
    render(<RouterProvider router={createRouter({ routeTree: createRootRoute({ component: RoutePending }), history: createMemoryHistory() })} />);
  const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

  const inTime = waiting();
  await pass(5_000);
  expect(fetched, "nobody is known yet").not.toHaveBeenCalled();
  act(() => void queryClient.setQueryData(sessionQuery.queryKey, whoAmI()));
  await pass(500);
  inTime.unmount();
  await pass(5_000);
  expect(fetched, "the page came in time").not.toHaveBeenCalled();

  waiting();
  await pass(700);
  expect(fetched).toHaveBeenCalledOnce();
});

it("is in with the sidebar's menus, so the first slow page a press opens never leaves its place empty", async () => {
  window.history.replaceState(null, "", "/orgs/org_1/providers");
  onTestFinished(() => window.history.replaceState(null, "", "/"));
  await import("./sidebar-menus");
  await vi.dynamicImportSettled();
  const root = createRootRoute();
  const app = createRoute({ getParentRoute: () => root, id: "_app" });
  const page = createRoute({
    getParentRoute: () => app,
    path: "/orgs/$org/providers",
    component: () => (
      <Suspense fallback={<p>Nothing</p>}>
        <Loading />
      </Suspense>
    ),
  });
  const router = createRouter({
    routeTree: root.addChildren([app.addChildren([page])]),
    history: createMemoryHistory({ initialEntries: ["/orgs/org_1/providers"] }),
  });
  let empty = false;
  const watch = new MutationObserver(() => (empty ||= !!screen.queryByText("Nothing")));
  watch.observe(document.body, { childList: true, subtree: true });
  onTestFinished(() => watch.disconnect());
  render(<RouterProvider router={router} />);
  expect(await screen.findByRole("heading", { name: "Providers" })).toBeInTheDocument();
  expect(screen.getByRole("grid", { name: "Loading" })).toBeInTheDocument();
  expect(empty).toBe(false);
});
