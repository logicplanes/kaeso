import { screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ORG, OTHER_PROJECT, signedIn } from "~/test/fixtures";
import { apiKey, listed, projectData, projectPath } from "~/test/fixtures/project";
import { on, type ApiRequest } from "~/test/network";
import { renderApp } from "~/test/render";

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  sessionStorage.clear();
});

it("writes down where the pages left last were scrolled when the page goes, and does without storage", async () => {
  signedIn();
  projectData({ keys: [apiKey()] });
  const { router } = await renderApp(projectPath("keys"));
  await screen.findByRole("gridcell", { name: /checkout-web/ });
  // The shell's listeners come after the page; before them nobody hears it go, nor that a page is left.
  await waitFor(() => {
    window.dispatchEvent(new Event("pagehide"));
    expect(sessionStorage.getItem("kaeso:places")).not.toBeNull();
  });
  const left = router.state.location.state.__TSR_key;
  const body = document.querySelector<HTMLElement>("main [data-frame-body]");
  if (!body) throw new Error("The page has no body to scroll.");
  body.scrollTop = 320;
  await router.navigate({ href: projectPath("limits") });
  await screen.findByRole("heading", { name: "Limits", level: 1 });
  window.dispatchEvent(new Event("pagehide"));
  expect(JSON.parse(sessionStorage.getItem("kaeso:places") ?? "[]")).toContainEqual([left, 320]);

  const refused = vi.fn(() => {
    throw new DOMException("full", "QuotaExceededError");
  });
  vi.stubGlobal("sessionStorage", { setItem: refused });
  expect(() => window.dispatchEvent(new Event("pagehide"))).not.toThrow();
  expect(refused).toHaveBeenCalled();
});

it("knows the places from before a reload, and one noted since goes before them", async () => {
  sessionStorage.setItem(
    "kaeso:places",
    JSON.stringify([
      ["keys", 320],
      ["logs", 900],
    ]),
  );
  vi.resetModules();
  const { places } = await import("./places");
  places.set("logs", 40);
  await import("./listeners");
  expect([...places]).toEqual([
    ["keys", 320],
    ["logs", 40],
  ]);
});

describe("while the next page still loads", () => {
  const other = (tail: string) => `/orgs/${ORG}/projects/${OTHER_PROJECT}/${tail}`;
  const body = () => document.querySelector<HTMLElement>("main [data-frame-body]");
  const noted = () => {
    window.dispatchEvent(new Event("pagehide"));
    return JSON.parse(sessionStorage.getItem("kaeso:places") ?? "null") as [string, number][] | null;
  };
  /** The keys of a project, read down to 320px. The other project's never come, so its page stays empty and at its top. */
  async function reading() {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/keys", ({ params }: ApiRequest) =>
      params["project"] === OTHER_PROJECT ? new Promise(() => undefined) : listed([apiKey()]),
    );
    const { router } = await renderApp(projectPath("keys"));
    await screen.findByRole("gridcell", { name: /checkout-web/ });
    await waitFor(() => expect(noted()).not.toBeNull());
    const first = body();
    if (!first) throw new Error("The page has no body to scroll.");
    first.scrollTop = 320;
    const toOther = async () => {
      const before = body();
      void router.navigate({ href: other("keys") });
      await waitFor(() => expect(body()).not.toBe(before));
      await waitFor(() => expect(body()).not.toBeNull());
      expect(body()?.scrollTop).toBe(0);
      expect(router.state.resolvedLocation?.pathname).toBe(projectPath("keys"));
    };
    const stands = async (place: number) => {
      await screen.findByRole("gridcell", { name: /checkout-web/ });
      await waitFor(() => expect(body()?.scrollTop).toBe(place));
    };
    return { router, first, toOther, stands };
  }

  it("takes the place again when people go back", async () => {
    const { router, toOther, stands } = await reading();
    await toOther();
    router.history.back();
    await stands(320);
  });

  it("keeps the place when people go on to a third page", async () => {
    const { router, toOther, stands } = await reading();
    await toOther();
    await router.navigate({ href: other("limits") });
    await screen.findByRole("heading", { name: "Limits", level: 1 });
    router.history.go(-2);
    await stands(320);
  });

  it("takes the place again of an earlier visit to the same address", async () => {
    const { router, toOther, stands } = await reading();
    await router.navigate({ href: other("limits") });
    await screen.findByRole("heading", { name: "Limits", level: 1 });
    await router.navigate({ href: projectPath("keys") });
    await stands(0);
    await toOther();
    router.history.go(-3);
    await stands(320);
  });

  it("forgets the place of a page people never left", async () => {
    const { router, first } = await reading();
    const key = router.state.location.state.__TSR_key;
    const isNoted = () => noted()?.some(([entry]) => entry === key);
    void router.navigate({ href: other("keys") });
    await waitFor(() => expect(isNoted()).toBe(true));
    expect(body()).toBe(first);
    router.history.back();
    await waitFor(() => expect(isNoted()).toBe(false));
    expect(body()).toBe(first);
    expect(first.scrollTop).toBe(320);
  });
});

it("keeps the place of a list that is left again before it has grown that long", async () => {
  signedIn();
  projectData({ keys: [apiKey()] });
  let room = 1_000;
  const places = new WeakMap<Element, number>();
  vi.spyOn(HTMLElement.prototype, "scrollTop", "get").mockImplementation(function (this: HTMLElement) {
    return places.get(this) ?? 0;
  });
  vi.spyOn(HTMLElement.prototype, "scrollTop", "set").mockImplementation(function (this: HTMLElement, to: number) {
    places.set(this, Math.min(to, room));
  });
  const { router } = await renderApp(projectPath("keys"));
  const body = () => document.querySelector<HTMLElement>("main [data-frame-body]");
  await screen.findByRole("gridcell", { name: /checkout-web/ });
  await waitFor(() => {
    window.dispatchEvent(new Event("pagehide"));
    expect(sessionStorage.getItem("kaeso:places")).not.toBeNull();
  });
  const first = body();
  if (!first) throw new Error("The page has no body to scroll.");
  first.scrollTop = 320;
  await router.navigate({ href: projectPath("limits") });
  await screen.findByRole("heading", { name: "Limits", level: 1 });
  room = 40;
  router.history.back();
  await screen.findByRole("gridcell", { name: /checkout-web/ });
  // Its next rows are on their way, as a list that grows says. One that has nothing on its way and stands still is as long as it
  // will be, and its place is given up after a second, which a busy machine takes here.
  body()?.insertAdjacentHTML("beforeend", '<div aria-busy="true"></div>');
  await waitFor(() => expect(body()?.scrollTop).toBe(40));
  await new Promise((resolve) => setTimeout(resolve, 1_200));
  router.history.forward();
  await screen.findByRole("heading", { name: "Limits", level: 1 });
  room = 1_000;
  router.history.back();
  await screen.findByRole("gridcell", { name: /checkout-web/ });
  await waitFor(() => expect(body()?.scrollTop).toBe(320));
});

it("starts without places where the storage holds none it can read", async () => {
  sessionStorage.setItem("kaeso:places", "not json");
  vi.resetModules();
  await expect(import("./listeners")).resolves.toHaveProperty("default");
});
