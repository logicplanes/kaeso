import { screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { signedIn } from "~/test/fixtures";
import { available, updates } from "~/test/fixtures/instance-account";
import { on, page } from "~/test/network";
import { renderApp } from "~/test/render";

// Every update names the console's files anew, so a page that was open meanwhile asks for windows that are gone.
const gone = vi.hoisted(() => () => {
  throw new TypeError("Failed to fetch dynamically imported module");
});
vi.mock("./update-dialog", gone);
vi.mock("./maintainers-sheets", gone);
vi.mock("~/kaeso/release/release-notes", gone);

beforeEach(() => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  vi.spyOn(console, "warn").mockImplementation(() => undefined);
});
afterEach(() => void vi.restoreAllMocks());

describe("a window whose file an update took away", () => {
  it.each([
    ["/settings/instance/updates", "Release notes", updates()],
    ["/settings/instance/updates", "Update now", available()],
    ["/settings/instance/updates", "See what it says", updates()],
    ["/settings/instance/updates", "See how it's sent", updates()],
    ["/settings/about", "Version 40.4.2", updates()],
  ])("%s: %s leaves the page as it is and says what is missing", async (path, press, status) => {
    signedIn();
    on("GET", "instance/updates", status);
    on("GET", "instance/updates/jobs", page([]));
    on("GET", "me/whats-new", {
      current: "40.4.2",
      seen: "40.4.2",
      releases: [],
      running: { version: "40.4.2", published_at: null, prerelease: false, notes: "Streams keep their last chunk.", url: "", art: null },
      updated: null,
    });
    const { user } = await renderApp(path);
    await user.click(await screen.findByRole("button", { name: press }));
    expect((await screen.findAllByText("Part of the console couldn't load")).length).toBeGreaterThan(0);
    expect(screen.getByRole("heading", { level: 1 })).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("button", { name: press })).toBeEnabled());
  });
});
