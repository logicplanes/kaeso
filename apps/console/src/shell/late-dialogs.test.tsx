import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { requestRecentSignIn } from "~/auth/recent-sign-in-store";
import { setViewAs, viewingAs } from "~/auth/view-as";
import { ALL_ORG_RIGHTS, ALL_PROJECT_RIGHTS, ORG, project, signedIn, signedOut } from "~/test/fixtures";
import { listed, projectData, projectPath } from "~/test/fixtures/project";
import { on, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import { openCreateOrg } from "./create-org-host";
import { openFeedback } from "./feedback-host";
import { openPalette } from "./palette-store";
import { openShortcutSheet } from "./shortcuts-store";
import { toast } from "./toast";
import { showWhatsNew } from "./whats-new-request";

// The tab was open before an update: none of these files is there any more.
const gone = vi.hoisted(() => () => {
  throw new TypeError("Failed to fetch dynamically imported module");
});
vi.mock("./create-org-dialog", gone);
vi.mock("./feedback-dialog", gone);
vi.mock("./palette-ui", gone);
vi.mock("./shortcut-sheet", gone);
vi.mock("./view-as-banner", gone);
vi.mock("./whats-new-dialog", gone);
vi.mock("~/auth/recent-sign-in-dialog", gone);
vi.mock("~/kaeso/share-dialog", gone);
vi.mock("~/kaeso/overview/period-menu", gone);
vi.mock("~/features/project/analytics-breakdown", gone);
vi.mock("~/features/sign-in/sign-in-steps", gone);
vi.mock("~/kaeso/allowed-networks", gone);

const viewAs = () =>
  setViewAs({
    org: ORG,
    kind: "role",
    id: "member",
    name: "Member",
    role: { id: "member", kind: "builtin", name: "Member" },
    rights: ALL_ORG_RIGHTS,
    everyProject: ALL_PROJECT_RIGHTS,
    projects: new Map(),
  });

const TITLE = "Part of the console couldn't load";

describe("what a person opens after an update took its file", () => {
  const warned = vi.spyOn(toast, "warning");
  const said = () => waitFor(() => expect(warned).toHaveBeenCalledWith(TITLE, expect.objectContaining({ id: "late-part" })));
  const page = () => expect(screen.getByRole("heading", { level: 1, name: "Overview" })).toBeInTheDocument();

  beforeEach(() => {
    warned.mockClear();
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", "orgs/:org/projects/:project/usage", { data: [] });
    on("GET", "orgs/:org/projects/:project/usage/span", { first_day: "2026-09-01", last_day: "2026-10-14" });
    on("GET", "orgs/:org/projects/:project/usage/timeline", { data: [] });
    on("GET", "orgs/:org/security", { shared_links: { allow: "anyone", max_days: null } });
  });

  it.each([
    ["a new organization", openCreateOrg],
    ["feedback", openFeedback],
    ["the shortcuts", openShortcutSheet],
    ["search", openPalette],
    ["search by its keys", () => fireEvent.keyDown(window, { key: "k", ctrlKey: true })],
    ["What's new", showWhatsNew],
    ["another role's view", viewAs],
  ])("answers every try to open %s, and the page stays", async (_, open) => {
    await renderApp(projectPath());
    await screen.findByRole("heading", { level: 1, name: "Overview" });
    for (let press = 0; press < 2; press++) {
      warned.mockClear();
      act(open);
      await said();
      page();
    }
  });

  it("lets go of what waits for a sign-in that can't be shown", async () => {
    await renderApp(projectPath());
    await screen.findByRole("heading", { level: 1, name: "Overview" });
    let again: Promise<boolean> | undefined;
    for (let press = 0; press < 2; press++) {
      warned.mockClear();
      act(() => void (again = requestRecentSignIn()));
      await expect(again).resolves.toBe(false);
      await said();
      page();
    }
  });

  it("ends another role's view that nothing on the page would tell of", async () => {
    await renderApp(projectPath());
    await screen.findByRole("heading", { level: 1, name: "Overview" });
    act(viewAs);
    await waitFor(() => expect(viewingAs()).toBeNull());
  });

  it("says nothing where What's new would have come on its own", async () => {
    const release = {
      version: "40.5.0",
      published_at: "2026-10-15T12:00:00Z",
      prerelease: false,
      notes: "",
      url: "https://github.com/logicplanes/kaeso/releases/tag/v40.5.0",
    };
    on("GET", "me/whats-new", { current: "40.5.0", seen: "40.4.0", running: release, releases: [release] });
    await renderApp(projectPath());
    await waitFor(() => expect(console.error).toHaveBeenCalled());
    page();
    expect(warned).not.toHaveBeenCalled();
  });

  it("answers every press on Share, and on a phone on the days shown", async () => {
    asPhone();
    const { user } = await renderApp(projectPath());
    for (const name of [/^Share/, "14d, Days shown"]) {
      const button = await screen.findByRole("button", { name });
      await waitFor(() => expect(button).toBeEnabled());
      for (let press = 0; press < 2; press++) {
        warned.mockClear();
        await user.click(screen.getByRole("button", { name }));
        await said();
        page();
      }
    }
  });

  it("reloads from the notice, and from a page whose whole content is missing", async () => {
    const reload = vi.spyOn(window.location, "reload").mockImplementation(() => undefined);
    const { user } = await renderApp(projectPath("analytics/breakdown"));
    await user.click(await screen.findByRole("button", { name: "Reload" }));
    expect(reload).toHaveBeenCalledTimes(1);
    act(openFeedback);
    await said();
    const notice = warned.mock.calls.at(-1)?.[1] as { action: { onClick: () => void } };
    notice.action.onClick();
    expect(reload).toHaveBeenCalledTimes(2);
    reload.mockRestore();
  });

  it("keeps the project's other settings beside the one that is missing", async () => {
    on("GET", "orgs/:org/projects/:project", project());
    await renderApp(projectPath("settings"));
    const missing = await screen.findByText(TITLE);
    expect(missing.closest("main")).not.toBeNull();
    expect(screen.getByRole("textbox", { name: "Project name" })).toBeEnabled();
    expect(warned).not.toHaveBeenCalled();
  });

  it("doesn't use up a sign-in link while what its second step needs is missing", async () => {
    signedOut();
    on("POST", "auth/magic-link/lookup", { email: "ada@example.com", expires_at: new Date(Date.now() + 900_000).toISOString() });
    const failed = vi.spyOn(toast, "error");
    const { user } = await renderApp("/auth/magic-link#token=mgl_1");
    await user.click(await screen.findByRole("button", { name: "Sign in" }));
    await waitFor(() => expect(failed).toHaveBeenCalled());
    expect(requests("POST", "auth/magic-link/verify")).toHaveLength(0);
    expect(screen.getByRole("button", { name: "Sign in" })).toBeEnabled();
    failed.mockRestore();
  });
});
