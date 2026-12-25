import { act, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { requestRecentSignIn } from "~/auth/recent-sign-in-store";
import { signedIn } from "~/test/fixtures";
import { listed, projectData, projectPath } from "~/test/fixtures/project";
import { on } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import { openCreateOrg } from "./create-org-host";
import { openFeedback } from "./feedback-host";
import { openShortcutSheet } from "./shortcuts-store";
import { toast } from "./toast";

// The tab was open before an update: none of these files is there any more.
const gone = vi.hoisted(() => () => {
  throw new TypeError("Failed to fetch dynamically imported module");
});
vi.mock("./create-org-dialog", gone);
vi.mock("./feedback-dialog", gone);
vi.mock("./shortcut-sheet", gone);
vi.mock("~/auth/recent-sign-in-dialog", gone);
vi.mock("~/kaeso/share-dialog", gone);
vi.mock("~/kaeso/overview/period-menu", gone);
vi.mock("~/features/project/analytics-breakdown", gone);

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
    act(() => void (again = requestRecentSignIn()));
    await expect(again).resolves.toBe(false);
    await said();
    page();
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
});
