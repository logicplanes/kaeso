import { screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ORG, signedIn } from "~/test/fixtures";
import { on } from "~/test/network";
import { overview as answer } from "~/test/fixtures/overview";
import { renderApp } from "~/test/render";

// The banner's own code never arrives here, so the place it keeps while that code loads stays on the page.
vi.mock("./release-banner", async () => {
  await new Promise(() => {});
  return {};
});

function overview() {
  signedIn();
  on("GET", "orgs/:org/overview", answer());
}

const preRelease = {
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
};

describe("the release banner's place while its code loads", () => {
  it("is a slim row for a release, so the figures below don't drop when the banner arrives", async () => {
    overview();
    await renderApp(`/orgs/${ORG}`);
    const news = await screen.findByRole("group", { name: "News" });
    expect(news).toHaveAttribute("aria-busy", "true");
    expect(within(news).getByRole("button", { name: "What's new" })).toBeInTheDocument();
    expect(news.querySelectorAll("p")).toHaveLength(1);
  });

  it("is a slim row for a pre-release from the first frame, since the page waits for what's new", async () => {
    overview();
    on("GET", "me/whats-new", () => new Promise((answer) => setTimeout(() => answer(preRelease), 300)));
    await renderApp(`/orgs/${ORG}`);
    const news = screen.getByRole("group", { name: "News" });
    expect(news).toHaveAttribute("aria-busy", "true");
    expect(within(news).getByRole("button", { name: "What's new" })).toBeInTheDocument();
    // Only the kind beside the name: a slim row has no summary.
    expect(news.querySelectorAll("p")).toHaveLength(1);
  });

  it("isn't kept once someone has closed a release's banner", async () => {
    window.localStorage.setItem("kaeso:release-dismissed", "40.4.2");
    overview();
    await renderApp(`/orgs/${ORG}`);
    expect(await screen.findByRole("heading", { name: "Nothing needs you" })).toBeInTheDocument();
    expect(screen.queryByRole("group", { name: "News" })).not.toBeInTheDocument();
  });
});
