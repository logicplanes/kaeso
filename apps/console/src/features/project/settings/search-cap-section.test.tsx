import { screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ALL_PROJECT_RIGHTS, project, signedIn, without } from "~/test/fixtures";
import { notifications } from "~/test/fixtures/org";
import { logSettings, projectData, projectPath } from "~/test/fixtures/project";
import { on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const CAP = "orgs/:org/projects/:project/search-cap";
const NAME = "Web searches under a spend budget";

function setUp({ rights, searches = 5, archived = false }: { rights?: string[]; searches?: number; archived?: boolean } = {}) {
  signedIn({ ...(rights ? { projectRights: rights } : {}), projects: [project(archived ? { archived_at: "2026-11-01T00:00:00Z" } : {})] });
  projectData();
  on("GET", "orgs/:org/projects/:project/logs/settings", logSettings());
  on("GET", "orgs/:org/projects/:project/usage-cost", { enabled: true });
  on("GET", CAP, { searches });
}

describe("project search cap", () => {
  it("changes how many searches Kaeso caps an uncapped web search at, or refuses it", async () => {
    setUp();
    let current = { searches: 5 };
    on("GET", CAP, () => current);
    on("PATCH", CAP, ({ body }: { body: { searches: number } }) => (current = { searches: body.searches }));
    const { user } = await renderApp(projectPath("settings"));

    expect(await screen.findByRole("heading", { name: "Web searches under a spend budget" })).toBeInTheDocument();
    const select = await screen.findByRole("combobox", { name: NAME });
    await waitFor(() => expect(select).toHaveTextContent("5 searches"));
    await user.click(select);
    await user.click(await screen.findByRole("option", { name: "2 searches" }));
    expect(await notifications().findByText("Web searches without a cap run up to 2 searches")).toBeInTheDocument();
    await user.click(screen.getByRole("combobox", { name: NAME }));
    await user.click(await screen.findByRole("option", { name: "Refuse the request" }));
    expect(await notifications().findByText("Web searches without a cap are refused")).toBeInTheDocument();
    expect(requests("PATCH", CAP).map((r) => r.body)).toEqual([{ searches: 2 }, { searches: 0 }]);
  });

  it("shows a cap set through the API that the list doesn't offer", async () => {
    setUp({ searches: 7 });
    await renderApp(projectPath("settings"));
    await waitFor(() => expect(screen.getByRole("combobox", { name: NAME })).toHaveTextContent("7 searches"));
  });

  it("can't change without the right to manage limits", async () => {
    setUp({ rights: without("limits.manage") });
    await renderApp(projectPath("settings"));
    const select = await screen.findByRole("combobox", { name: NAME });
    await waitFor(() => expect(select).toHaveTextContent("5 searches"));
    expect(select).toBeDisabled();
  });

  it("can't change in an archived project", async () => {
    setUp({ archived: true });
    await renderApp(projectPath("settings"));
    const select = await screen.findByRole("combobox", { name: NAME });
    await waitFor(() => expect(select).toHaveTextContent("5 searches"));
    expect(select).toBeDisabled();
    expect(screen.getByText("An archived project can't change")).toBeInTheDocument();
  });

  it("isn't shown to someone who doesn't see the limits", async () => {
    setUp({ rights: ALL_PROJECT_RIGHTS.filter((r) => !r.startsWith("limits.")) });
    await renderApp(projectPath("settings"));
    expect(await screen.findByRole("heading", { name: "Cost in replies" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "Web searches under a spend budget" })).not.toBeInTheDocument();
    expect(requests("GET", CAP)).toHaveLength(0);
  });
});
