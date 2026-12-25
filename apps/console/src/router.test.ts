import { describe, expect, it, vi } from "vitest";
import { onScreen } from "./test/phone";
import { createAppRouter, loadPageChunks } from "./router";

function loadedFor(pathname: string) {
  const router = createAppRouter();
  const load = vi.spyOn(router, "loadRouteChunk");
  return { done: loadPageChunks(router, pathname), routes: () => load.mock.calls.map(([route]) => route.id) };
}

describe("loading a page's code at start", () => {
  it("asks for the code of every route the sign-in page is made of", async () => {
    const { done, routes } = loadedFor("/sign-in");
    expect(routes()).toEqual(["__root__", "/sign-in"]);
    await expect(done).resolves.toBeDefined();
  });

  it("asks for the frame and the project's overview together", () => {
    const { routes } = loadedFor("/orgs/northwind/projects/support-bot");
    expect(routes()).toEqual(["__root__", "/_app", "/_app/orgs/$org", "/_app/orgs/$org/projects/$project", "/_app/orgs/$org/projects/$project/"]);
  });

  it("settles even when a route's code can't be fetched", async () => {
    const router = createAppRouter();
    vi.spyOn(router, "loadRouteChunk").mockRejectedValue(new Error("offline"));
    await expect(loadPageChunks(router, "/sign-in")).resolves.toEqual([
      { status: "rejected", reason: new Error("offline") },
      { status: "rejected", reason: new Error("offline") },
    ]);
  });
});

describe("a page that takes a moment", () => {
  it.each([
    ["on a phone, where nothing else answers the press", { width: 390, height: 844, touch: true }, 150],
    ["in a wide window, whose sidebar marks what was pressed", { width: 1440 }, 450],
    ["in a small one, whose rail does", { width: 480 }, 450],
  ])("shows its shape %s, and never holds the page back for it", (_, size, wait) => {
    onScreen(size);
    expect(createAppRouter().options).toMatchObject({ defaultPendingMs: wait, defaultPendingMinMs: 0 });
  });
});
