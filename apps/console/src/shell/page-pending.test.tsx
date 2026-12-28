import { render, waitFor } from "@testing-library/react";
import { createMemoryHistory, createRootRoute, createRouter, RouterProvider } from "@tanstack/react-router";
import { expect, it } from "vitest";
import { AppFrame } from "@logicplanes/kaeso-ui";
import { endsWithItsTest } from "~/test/render";
import { PagePending } from "./page-pending";

async function pendingAt(path: string) {
  const Frame = () => (
    <AppFrame sidebar={null}>
      <PagePending />
    </AppFrame>
  );
  const router = createRouter({
    routeTree: createRootRoute({ component: Frame, notFoundComponent: Frame }),
    history: createMemoryHistory({ initialEntries: [path] }),
  });
  endsWithItsTest(router);
  render(<RouterProvider router={router} />);
  await waitFor(() => expect(document.querySelector("[data-bars-at-once]")).toBeInTheDocument());
  return document.querySelectorAll("header [data-bars-at-once] > *").length;
}

it("keeps the room for the tabs of a project's tools, and only on the tab that has the list", async () => {
  expect(await pendingAt("/orgs/org_a/projects/proj_a/tools")).toBe(3);
});

it("keeps no room for tabs where the page opens on another one", async () => {
  expect(await pendingAt("/orgs/org_a/projects/proj_a/tools?tab=servers")).toBe(0);
});

it("shows a bar for the name of settings it doesn't know", async () => {
  await pendingAt("/settings/orgs/org_a/something-new");
  expect(document.querySelector("header h1, h1")?.textContent.trim()).toBe("");
});

it.each([
  ["/settings/account/profile", "Profile"],
  ["/settings/orgs/org_a/members", "Members"],
  ["/settings/instance/general", "General"],
])("shows the title of %s alone, as the page itself will", async (path, title) => {
  await pendingAt(path);
  expect(document.querySelector("h1")?.textContent).toBe(title);
});
