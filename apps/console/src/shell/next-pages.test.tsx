import { waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { signedIn, without } from "~/test/fixtures";
import { projectData, projectPath } from "~/test/fixtures/project";
import { renderApp } from "~/test/render";

vi.unmock("~/shell/next-pages");
vi.mock("./use-phone", async (original) => ({ ...(await original<typeof import("./use-phone")>()), later: () => 0 }));

const PAGE = "/_app/orgs/$org/projects/$project/";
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
});

describe("the pages somebody is likely to open next", () => {
  it("come one after the other, the usual first, without those the person has no right to", async () => {
    signedIn({ projectRights: without("playground.use") });
    projectData();
    const pages = await settingsPage();
    hide(false);
    await waitFor(() => expect(pages()).toEqual(["logs", "", "models", "analytics", "keys"]));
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
