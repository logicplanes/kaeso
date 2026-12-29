import { act, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ORG, signedIn, withRights, without } from "~/test/fixtures";
import { projectData, projectPath } from "~/test/fixtures/project";
import { renderApp } from "~/test/render";

vi.unmock("~/shell/next-pages");
vi.mock("./use-phone", async (original) => ({ ...(await original<typeof import("./use-phone")>()), later: () => 0 }));

const ORG_PAGE = "/_app/orgs/$org/";
const PAGE = `${ORG_PAGE}projects/$project/`;
const pause = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));
const hide = (hidden: boolean) => Object.defineProperty(document, "hidden", { configurable: true, value: hidden });

/** A tab nobody looks at yet that stands on the project's settings, and the pages it has fetched the code of since, in order. */
async function settingsPage(answer: () => Promise<void> = () => Promise.resolve()) {
  hide(true);
  const { router } = await renderApp(projectPath("settings"));
  const load = vi.spyOn(router, "loadRouteChunk").mockImplementation(answer);
  return () => [...new Set(load.mock.calls.map(([route]) => route.id))].filter((id) => id.startsWith(PAGE)).map((id) => id.slice(PAGE.length));
}

beforeEach(() => () => {
  Reflect.deleteProperty(document, "hidden");
  Reflect.deleteProperty(navigator, "connection");
  vi.restoreAllMocks();
});

describe("the pages somebody is likely to open next", () => {
  it("come one after the other, the usual first, without those the person has no right to", async () => {
    signedIn({ projectRights: without("playground.use") });
    projectData();
    const pages = await settingsPage();
    hide(false);
    await waitFor(() => expect(pages()).toEqual(["logs", "", "models", "analytics", "keys"]));
  });

  it("are a project's overview and the organization's pages for someone in an organization", async () => {
    withRights(["org.view", "provider_credentials.view"]);
    hide(true);
    const { router } = await renderApp(`/orgs/${ORG}/projects`);
    const load = vi.spyOn(router, "loadRouteChunk").mockResolvedValue(undefined);
    hide(false);
    const pages = () => [...new Set(load.mock.calls.map(([route]) => route.id))].filter((id) => id.startsWith(ORG_PAGE)).map((id) => id.slice(ORG_PAGE.length));
    await waitFor(() => expect(pages()).toEqual(["projects/$project", "projects/$project/", "", "providers"]));
  });

  it("wait while nobody looks at the tab", async () => {
    signedIn();
    projectData();
    const pages = await settingsPage();
    await pause(500);
    expect(pages()).toEqual([]);
  });

  it.each([{ saveData: true }, { effectiveType: "2g" }, { effectiveType: "slow-2g" }])("don't come by themselves on %o", async (line) => {
    signedIn();
    projectData();
    const pages = await settingsPage();
    Object.defineProperty(navigator, "connection", { configurable: true, value: line });
    hide(false);
    await pause(500);
    expect(pages()).toEqual([]);
  });

  it("don't come without a connection", async () => {
    signedIn();
    projectData();
    const pages = await settingsPage();
    vi.spyOn(navigator, "onLine", "get").mockReturnValue(false);
    hide(false);
    await pause(500);
    expect(pages()).toEqual([]);
  });

  it("aren't asked for again when somebody comes back to the project", async () => {
    signedIn();
    projectData();
    hide(true);
    const { router } = await renderApp(projectPath("settings"));
    const load = vi.spyOn(router, "loadRouteChunk").mockResolvedValue(undefined);
    const logs = () => load.mock.calls.filter(([route]) => route.id === `${PAGE}logs`).length;
    hide(false);
    await waitFor(() => expect(load.mock.calls.some(([route]) => route.id === `${PAGE}keys`)).toBe(true));
    await act(() => router.navigate({ to: "/settings/account/profile" }));
    await act(() => router.navigate({ to: projectPath("settings") }));
    await pause(500);
    expect(logs()).toBe(1);
  });

  it("are those of the new place once somebody has gone on to another", async () => {
    signedIn();
    projectData();
    hide(true);
    const { router } = await renderApp(projectPath("settings"));
    await act(() => router.navigate({ to: "/settings/account/profile" }));
    const load = vi.spyOn(router, "loadRouteChunk").mockResolvedValue(undefined);
    hide(false);
    await pause(500);
    expect(load).not.toHaveBeenCalled();
  });

  it("aren't asked for any more once one is gone, as after an update", async () => {
    signedIn();
    projectData();
    const pages = await settingsPage(() => Promise.reject(new Error("gone")));
    hide(false);
    await waitFor(() => expect(pages()).toEqual(["logs"]));
    await pause(500);
    expect(pages()).toEqual(["logs"]);
  });
});
