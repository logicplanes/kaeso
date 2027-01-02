import { cleanup, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ORG, signedIn } from "~/test/fixtures";
import { overview } from "~/test/fixtures/overview";
import { apiError, on } from "~/test/network";
import { renderApp } from "~/test/render";

describe("the release over the organization's overview", () => {
  it("leads with the release this install runs and opens what's new from it", async () => {
    signedIn();
    on("GET", "orgs/:org/overview", overview());
    const { user } = await renderApp(`/orgs/${ORG}`);
    const news = await screen.findByRole("group", { name: "News" });
    expect(news).toHaveTextContent("Running now");
    expect(news).toHaveTextContent("Kaeso 40.4.2");
    expect(news).not.toHaveTextContent("Search on every list.");
    await user.click(within(news).getByRole("button", { name: "What's new" }));
    expect(await screen.findByRole("dialog")).toHaveTextContent("40.4.2");
  });

  it("closes the release banner for good, until a newer release brings it back", async () => {
    signedIn();
    on("GET", "orgs/:org/overview", overview());
    const { user } = await renderApp(`/orgs/${ORG}`);
    const news = await screen.findByRole("group", { name: "News" });
    const remembered = () => window.localStorage.getItem("kaeso:release-banner");
    expect(remembered(), "the next visit's outline keeps its room").toBe("1");
    await user.click(within(news).getByRole("button", { name: "Dismiss" }));
    expect(screen.queryByRole("group", { name: "News" })).not.toBeInTheDocument();
    expect(remembered()).toBeNull();
    // Nothing stays above the board, so it moves up into the banner's place.
    expect(document.querySelector(".today-page")?.firstElementChild).toHaveClass("today-board");
    cleanup();

    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "Nothing needs you" })).toBeInTheDocument();
    expect(screen.queryByRole("group", { name: "News" })).not.toBeInTheDocument();
  });

  it("brings the banner back for a release newer than the one whose banner was closed", async () => {
    window.localStorage.setItem("kaeso:release-dismissed", "40.4.2");
    signedIn();
    on("GET", "orgs/:org/overview", overview());
    on("GET", "me/whats-new", {
      current: "40.4.2",
      seen: "40.4.2",
      releases: [
        {
          version: "40.5.0-rc.1",
          published_at: "2026-10-15T12:00:00Z",
          prerelease: true,
          notes: "Faster lists.",
          url: "https://github.com/logicplanes/kaeso/releases/tag/v40.5.0-rc.1",
          art: null,
        },
      ],
      running: {
        version: "40.4.2",
        published_at: "2026-10-14T12:00:00Z",
        prerelease: false,
        notes: "Search on every list.",
        url: "https://github.com/logicplanes/kaeso/releases/tag/v40.4.2",
        art: null,
      },
    });
    await renderApp(`/orgs/${ORG}`);
    const next = await screen.findByRole("group", { name: "News", hidden: true });
    await waitFor(() => expect(next).toHaveTextContent("Kaeso 40.5.0-rc.1"));
    expect(next).toHaveTextContent("New pre-release");
  });

  it("leaves the release banner out when what's new can't load, and shows the figures", async () => {
    signedIn();
    on("GET", "orgs/:org/overview", overview());
    on("GET", "me/whats-new", () => apiError(503, "unavailable", "Try again in a minute."));
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "Nothing needs you" })).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("group", { name: "News" })).not.toBeInTheDocument());
  });

  it("announces a release newer than the one running", async () => {
    signedIn();
    on("GET", "orgs/:org/overview", overview());
    on("GET", "me/whats-new", {
      current: "40.4.2",
      seen: "40.4.2",
      releases: [
        {
          version: "40.5.0",
          published_at: "2026-10-14T12:00:00Z",
          prerelease: false,
          notes: "## Added",
          url: "https://github.com/logicplanes/kaeso/releases/tag/v40.5.0",
          art: { version: 1, seed: 42, style: "albers", palette: 3 },
        },
        { version: "40.4.1", published_at: null, prerelease: false, notes: "", url: "https://github.com/logicplanes/kaeso/releases/tag/v40.4.1", art: null },
      ],
      running: {
        version: "40.4.2",
        published_at: "2026-10-01T12:00:00Z",
        prerelease: false,
        notes: "Fixes.",
        url: "https://github.com/logicplanes/kaeso/releases/tag/v40.4.2",
        art: null,
      },
    });
    await renderApp(`/orgs/${ORG}`);
    const news = await screen.findByRole("group", { name: "News", hidden: true });
    expect(news).toHaveTextContent(/Kaeso 40\.5\.0.*New release/);
    expect(news).not.toHaveTextContent("Added");
  });

  it("calls a pre-release one under its name", async () => {
    signedIn();
    on("GET", "orgs/:org/overview", overview());
    on("GET", "me/whats-new", {
      current: "40.5.0-rc.1",
      seen: "40.5.0-rc.1",
      releases: [],
      running: {
        version: "40.5.0-rc.1",
        published_at: "2026-10-14T12:00:00Z",
        prerelease: true,
        notes: "Faster lists.",
        url: "https://github.com/logicplanes/kaeso/releases/tag/v40.5.0-rc.1",
        art: null,
      },
    });
    await renderApp(`/orgs/${ORG}`);
    const news = await screen.findByRole("group", { name: "News" });
    await waitFor(() => expect(news).toHaveTextContent("Kaeso 40.5.0-rc.1Pre-release, running nowWhat's new"));
    expect(news).not.toHaveTextContent("Faster lists.");
  });
});
