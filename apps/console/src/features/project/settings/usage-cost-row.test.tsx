import { screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { project, signedIn } from "~/test/fixtures";
import { hoverReason, notifications } from "~/test/fixtures/org";
import { logSettings, projectData, projectPath } from "~/test/fixtures/project";
import { on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const COST = "orgs/:org/projects/:project/usage-cost";
const NAME = "Cost in replies";

function setUp({ rights, enabled = true, archived = false }: { rights?: string[]; enabled?: boolean; archived?: boolean } = {}) {
  signedIn({ ...(rights ? { projectRights: rights } : {}), projects: [project(archived ? { archived_at: "2026-11-01T00:00:00Z" } : {})] });
  projectData();
  on("GET", "orgs/:org/projects/:project/logs/settings", logSettings());
  on("GET", COST, { enabled });
}

describe("project cost in replies", () => {
  it("is drawn with the rest of the page, its row already described, so Archive under it doesn't drop", async () => {
    setUp();
    const held: ((s: { enabled: boolean }) => void)[] = [];
    on("GET", COST, () => new Promise((r) => held.push(r)));
    await renderApp(projectPath("settings"));
    await waitFor(() => expect(requests("GET", COST)).toHaveLength(1));
    expect(screen.queryByRole("button", { name: "Archive project" })).not.toBeInTheDocument();
    held.splice(0).forEach((r) => r({ enabled: true }));
    expect(await screen.findByRole("button", { name: "Archive project" })).toBeInTheDocument();
    expect(screen.getByText("Adds usage.cost for keys whose owner may view costs.")).toBeInTheDocument();
  });

  it("turns the cost in replies off and on", async () => {
    setUp();
    let current = { enabled: true };
    on("GET", COST, () => current);
    on("PATCH", COST, ({ body }: { body: { enabled: boolean } }) => (current = { enabled: body.enabled }));
    const { user } = await renderApp(projectPath("settings"));

    const toggle = await screen.findByRole("switch", { name: NAME });
    expect(await screen.findByText("Adds usage.cost for keys whose owner may view costs.")).toBeInTheDocument();
    await waitFor(() => expect(toggle).toBeChecked());
    await user.click(toggle);
    expect(await notifications().findByText("Cost in replies turned off")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("switch", { name: NAME })).not.toBeChecked());
    await user.click(screen.getByRole("switch", { name: NAME }));
    expect(await notifications().findByText("Cost in replies turned on")).toBeInTheDocument();
    expect(requests("PATCH", COST).map((r) => r.body)).toEqual([{ enabled: false }, { enabled: true }]);
  });

  it("can't change in an archived project", async () => {
    setUp({ archived: true });
    const { user } = await renderApp(projectPath("settings"));
    await hoverReason(user, await screen.findByRole("switch", { name: NAME }), "An archived project can't change");
  });

  it("can't change without the right to edit the project", async () => {
    setUp({ rights: ["project.view"] });
    await renderApp(projectPath("settings"));
    const toggle = await screen.findByRole("switch", { name: NAME });
    await waitFor(() => expect(toggle).toBeChecked());
    expect(toggle).toHaveAttribute("aria-disabled", "true");
  });
});
