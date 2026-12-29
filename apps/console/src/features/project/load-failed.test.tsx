import { screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { signedIn } from "~/test/fixtures";
import { notifications } from "~/test/fixtures/org";
import { listed, projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on } from "~/test/network";
import { renderApp } from "~/test/render";

const refused = () => apiError(409, "conflict", "The project is being moved; try again.");

describe("a project page whose list couldn't load", () => {
  it.each([
    { page: "keys", path: "orgs/:org/projects/:project/keys", failed: "The keys couldn't load", empty: "No keys yet" },
    { page: "members", path: "orgs/:org/projects/:project/members", failed: "The members couldn't load", empty: "No members" },
    {
      page: "service-accounts",
      path: "orgs/:org/projects/:project/service-accounts",
      failed: "The service accounts couldn't load",
      empty: "No service accounts yet",
    },
    { page: "limits", path: "orgs/:org/projects/:project/limits", failed: "The limits couldn't load", empty: "No limits yet" },
  ])("says the $page couldn't load instead of showing an empty list", async ({ page, path, failed, empty }) => {
    signedIn();
    projectData();
    on("GET", path, refused);
    await renderApp(projectPath(page));
    expect(await screen.findByRole("heading", { name: failed })).toBeInTheDocument();
    const alert = screen.getByRole("heading", { name: failed }).closest("[role=alert]") as HTMLElement;
    expect(alert).toHaveTextContent("The project is being moved; try again.");
    expect(within(alert).getByRole("button", { name: "Try again" })).toBeEnabled();
    expect(screen.queryByText(empty)).not.toBeInTheDocument();
    expect((await notifications().findAllByText("The project is being moved; try again.")).length).toBeGreaterThan(0);
  });

  it("loads the list again from its own Try again", async () => {
    signedIn();
    projectData();
    on("GET", "orgs/:org/projects/:project/keys", refused);
    const { user } = await renderApp(projectPath("keys"));
    const failed = await screen.findByRole("heading", { name: "The keys couldn't load" });
    on("GET", "orgs/:org/projects/:project/keys", listed([]));
    await user.click(within(failed.closest("[role=alert]") as HTMLElement).getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("heading", { name: "No keys yet" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "The keys couldn't load" })).not.toBeInTheDocument();
  });
});
