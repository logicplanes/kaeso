import { screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { atFixtureTime } from "~/test/clock";
import { ORG, PROJECT, signedIn } from "~/test/fixtures";
import { usageRow as orgUsageRow } from "~/test/fixtures/org";
import { listed, projectData, projectPath, usageRow } from "~/test/fixtures/project";
import { on } from "~/test/network";
import { renderApp } from "~/test/render";

// None of these files is there at first; each can be had again from when the server is back.
const server = vi.hoisted(() => ({ gone: true }));
const lost = vi.hoisted(() => async (original: () => Promise<object>) => {
  if (server.gone) throw new TypeError("Failed to fetch dynamically imported module");
  return original();
});
vi.mock("@logicplanes/kaeso-ui/charts/timeseries", lost);
vi.mock("~/kaeso/overview/home-figures", lost);
vi.mock("~/features/org-home/org-glance", lost);
vi.mock("~/features/project/overview-glance", lost);

const TITLE = "Part of the console couldn't load";
const missing = () => screen.queryAllByText(TITLE).map((title) => title.closest("[role=alert]") as HTMLElement);

describe("a page with parts that couldn't load", () => {
  atFixtureTime();
  beforeEach(() => {
    server.gone = true;
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    signedIn();
  });

  it("brings back the part of the organization's overview that is asked for, and leaves the others", async () => {
    on("GET", "orgs/:org/usage", ({ query }: { query: URLSearchParams }) => ({
      data: [orgUsageRow(query.get("group_by") === "project" ? PROJECT : "2026-10-15", { requests: 30 })],
    }));
    on("GET", "orgs/:org/usage/timeline", { data: [] });
    const { user } = await renderApp(`/orgs/${ORG}`);
    await waitFor(() => expect(missing()).toHaveLength(3));
    expect(screen.getByRole("heading", { level: 1 })).toBeInTheDocument();
    server.gone = false;
    const glance = missing()[2] as HTMLElement;
    await user.click(within(glance).getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(missing()).toHaveLength(2));
    expect(await screen.findByRole("list", { name: "Projects" })).toBeInTheDocument();
  });

  it("brings back the project's figures, chart and lists one by one", async () => {
    projectData();
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", "orgs/:org/projects/:project/usage", { data: [usageRow({ key: "2026-10-15", requests: 400 })] });
    on("GET", "orgs/:org/projects/:project/usage/timeline", { data: [] });
    const { user } = await renderApp(projectPath());
    await waitFor(() => expect(missing()).toHaveLength(3));
    server.gone = false;
    for (const left of [2, 1, 0]) {
      await user.click(within(missing()[0] as HTMLElement).getByRole("button", { name: "Try again" }));
      await waitFor(() => expect(missing()).toHaveLength(left));
      expect(screen.getByRole("heading", { level: 1, name: "Overview" })).toBeInTheDocument();
    }
    expect(screen.getByRole("link", { name: "October spend" })).toBeInTheDocument();
  });
});
