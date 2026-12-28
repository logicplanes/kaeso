import { screen, waitFor } from "@testing-library/react";
import { expect, it, vi } from "vitest";
import { ORG, signedIn } from "~/test/fixtures";
import { member, paged, security } from "~/test/fixtures/org";
import { projectData, projectPath } from "~/test/fixtures/project";
import { sharedLink } from "~/test/fixtures/share";
import { on, page } from "~/test/network";
import { renderApp } from "~/test/render";

vi.mock("./share-dialog", () => {
  throw new TypeError("Failed to fetch dynamically imported module");
});

it.each([
  [projectPath("limits"), () => screen.findByRole("button", { name: "Share" })],
  [`/settings/orgs/${ORG}/shared-links`, () => screen.findByText("October spend")],
])("leaves %s as it was when the window's code can't be loaded", async (path, opens) => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);
  signedIn();
  projectData();
  on("GET", "orgs/:org/security", security({ shared_links: { allow: "anyone", max_days: null } }));
  on("GET", "orgs/:org/members", paged([member()]));
  on("GET", "orgs/:org/shared-links", page([sharedLink()]));
  const { user } = await renderApp(path);
  await waitFor(async () => expect(await opens()).toBeEnabled());
  await user.click(await opens());
  expect(await screen.findByText("Part of the console couldn't load")).toBeInTheDocument();
  expect(screen.queryByRole("heading", { name: /Share a read-only page|Change the link/ })).not.toBeInTheDocument();
  expect(await opens()).toBeInTheDocument();
});
