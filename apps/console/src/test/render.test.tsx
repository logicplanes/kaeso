import { describe, expect, it } from "vitest";
import { waitFor } from "@testing-library/react";
import { ORG, PROJECT, signedIn } from "./fixtures";
import { on, page, requests } from "./network";
import { renderApp, type RenderedApp } from "./render";

const settle = () => new Promise((resolve) => setTimeout(resolve, 50));

// In order: what the first test leaves behind is what the second one looks at.
describe("an app whose test ends while a page still loads", () => {
  const params = { org: ORG, project: PROJECT };
  let router: RenderedApp["router"];
  let answer = () => {};

  it("waits for the page's answer", async () => {
    signedIn();
    on("GET", "orgs/:org/projects/:project/limits", () => new Promise((resolve) => (answer = () => resolve(page([])))));
    ({ router } = await renderApp(`/orgs/${ORG}/projects/${PROJECT}/keys`));
    void router.navigate({ to: "/orgs/$org/projects/$project/limits", params });
    await waitFor(() => expect(requests("GET", "orgs/:org/projects/:project/limits")).toHaveLength(1));
  });

  it("shows nothing any more once the answer comes, nor when something opens another page", async () => {
    const shown = router.state.matches;
    answer();
    await settle();
    expect(router.state.matches).toBe(shown);
    void router.navigate({ to: "/orgs/$org/projects/$project/keys", params });
    await settle();
    expect(router.state.matches).toBe(shown);
  });
});
