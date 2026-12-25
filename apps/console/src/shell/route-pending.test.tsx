import { use } from "react";
import { act, render, screen, waitFor } from "@testing-library/react";
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from "@tanstack/react-router";
import { expect, it, onTestFinished, vi } from "vitest";
import { asPhone } from "~/test/phone";
import { endsWithItsTest } from "~/test/render";
import { lazyPending } from "./lazy-pending";
import { RoutePending } from "./route-pending";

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

it("leaves a small window the shape that stands there already, and only says that the console opens", async () => {
  asPhone();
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
