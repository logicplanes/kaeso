import { act, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { ApiError } from "~/api/errors";
import { toastApiError } from "~/api/toast-error";
import { signedIn } from "~/test/fixtures";
import { listed, projectData, projectPath } from "~/test/fixtures/project";
import { on } from "~/test/network";
import { renderApp } from "~/test/render";
import { openFeedback } from "./feedback-host";
import { openShortcutSheet } from "./shortcuts-store";

// The files are gone at first, and whether Kaeso was updated is answered when a test says so.
const server = vi.hoisted(() => ({ gone: true, updated: Promise.resolve(false) }));
const lost = vi.hoisted(() => async (original: () => Promise<object>) => {
  if (server.gone) throw new TypeError("Failed to fetch dynamically imported module");
  return original();
});
vi.mock("./feedback-dialog", lost);
vi.mock("./shortcut-sheet", lost);
vi.mock("~/auth/missing-right-toast", lost);
vi.mock("./newer", () => ({ wasUpdated: () => server.updated }));

const TITLE = "Part of the console couldn't load";

describe("the notice about a part that couldn't load", () => {
  beforeEach(async () => {
    server.gone = true;
    server.updated = Promise.resolve(false);
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    on("GET", "orgs/:org/projects/:project/usage/timeline", { data: [] });
    await renderApp(projectPath());
    await screen.findByRole("heading", { level: 1, name: "Overview" });
  });

  it("goes once the part opens after all", async () => {
    act(openFeedback);
    expect(await screen.findByText(TITLE)).toBeInTheDocument();
    server.gone = false;
    act(openFeedback);
    // By its name: the notice is a dialog too.
    await waitFor(() => expect(screen.getByRole("dialog", { name: "Send feedback" })).toBeInTheDocument());
    await waitFor(() => expect(screen.queryByText(TITLE)).not.toBeInTheDocument());
  });

  it("isn't shown any more where the part opened before the server said whether Kaeso was updated", async () => {
    let answer = (_: boolean) => {};
    const asked = vi.fn();
    server.updated = new Promise((resolve) => (answer = resolve));
    void server.updated.then(asked);
    act(openShortcutSheet);
    await waitFor(() => expect(console.error).toHaveBeenCalled());
    server.gone = false;
    act(openShortcutSheet);
    await waitFor(() => expect(screen.getByRole("dialog", { name: "Keyboard shortcuts" })).toBeInTheDocument());
    await act(async () => answer(true));
    expect(asked).toHaveBeenCalled();
    await new Promise((resolve) => setTimeout(resolve, 100));
    expect(screen.queryByText(TITLE)).not.toBeInTheDocument();
  });

  it("still says what was refused where the code that names the missing right is gone", async () => {
    toastApiError(new ApiError({ type: "permission_denied", status: 403, message: "You can't create keys here.", right: "keys.create" }));
    expect((await screen.findAllByText("You can't create keys here.")).length).toBeGreaterThan(0);
    expect(screen.queryByText(TITLE)).not.toBeInTheDocument();
  });
});
