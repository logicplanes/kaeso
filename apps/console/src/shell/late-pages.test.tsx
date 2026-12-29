import { screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { atFixtureTime } from "~/test/clock";
import { ORG, signedIn } from "~/test/fixtures";
import { overview } from "~/test/fixtures/overview";
import { on } from "~/test/network";
import { renderApp } from "~/test/render";

// None of these files is there at first; each can be had again from when the server is back.
const server = vi.hoisted(() => ({ gone: true }));
const lost = vi.hoisted(() => async (original: () => Promise<object>) => {
  if (server.gone) throw new TypeError("Failed to fetch dynamically imported module");
  return original();
});
vi.mock("~/kaeso/today/today-board", lost);

const TITLE = "Part of the console couldn't load";
const missing = () => screen.queryAllByText(TITLE).map((title) => title.closest("[role=alert]") as HTMLElement);

describe("a page with parts that couldn't load", () => {
  atFixtureTime();
  beforeEach(() => {
    server.gone = true;
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    signedIn();
  });

  it("brings back the board under the page's own title once it is asked for", async () => {
    on("GET", "orgs/:org/overview", overview());
    const { user } = await renderApp(`/orgs/${ORG}`);
    await waitFor(() => expect(missing()).toHaveLength(1));
    expect(screen.getByRole("heading", { level: 1, name: "Overview" })).toBeInTheDocument();
    server.gone = false;
    await user.click(screen.getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("heading", { name: "Nothing needs you" })).toBeInTheDocument();
    expect(missing()).toHaveLength(0);
  });
});
