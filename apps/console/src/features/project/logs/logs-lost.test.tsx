import { screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, it, vi } from "vitest";
import { signedIn } from "~/test/fixtures";
import { projectData, projectPath } from "~/test/fixtures/project";
import { logRow, logsData } from "~/test/fixtures/project-logs";
import { on, page } from "~/test/network";
import { renderApp } from "~/test/render";

// Gone at first, as in a tab that was open during an update; each comes back in the test that is about it.
const back = vi.hoisted(() => new Set<string>());
const lost = vi.hoisted(() => (file: string) => async (original: () => Promise<object>) => {
  if (!back.has(file)) throw new TypeError("Failed to fetch dynamically imported module");
  return original();
});
vi.mock("./tool-calls", (original) => lost("tool-calls")(original));
vi.mock("@logicplanes/kaeso-ui/charts/bar", (original) => lost("charts")(original));

beforeEach(() => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  signedIn();
  projectData();
  logsData({ rows: [logRow()] });
  on("GET", "orgs/:org/projects/:project/usage/timeline", page([{ start: new Date(Date.now() - 3_600_000).toISOString(), requests: 40, errors: 4 }]));
});

it("lists the requests though the chart over them can't be loaded, and draws it with another try", async () => {
  const { user } = await renderApp(projectPath("logs"));
  expect(await screen.findByRole("row", { name: /key_web/ })).toBeInTheDocument();
  const chart = screen.getByRole("region", { name: "Requests over time" });
  const again = await within(chart).findByRole("button", { name: "Try again" });
  back.add("charts");
  await user.click(again);
  await waitFor(() => expect(within(chart).queryByRole("button", { name: "Try again" })).not.toBeInTheDocument());
});

it("says in the place of the tool calls that they couldn't be loaded, with another try", async () => {
  on("GET", "orgs/:org/projects/:project/tool-calls", page([]));
  const { user } = await renderApp(projectPath("logs?kind=tools"));
  const again = await within(screen.getByRole("main")).findByRole("button", { name: "Try again" });
  back.add("tool-calls");
  await user.click(again);
  expect(await screen.findByRole("heading", { level: 1, name: "Request logs" })).toBeInTheDocument();
  await waitFor(() => expect(screen.queryByRole("button", { name: "Try again" })).not.toBeInTheDocument());
});
