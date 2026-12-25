import { screen } from "@testing-library/react";
import { expect, it } from "vitest";
import { signedIn } from "~/test/fixtures";
import { apiKey, listed, projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const KEYS = "orgs/:org/projects/:project/keys";

// In a file of its own: what one gateway answered counts until the console is loaded anew.
it("shows every key without an error when a gateway that isn't updated yet gives only a hundred at once", async () => {
  signedIn();
  projectData();
  on("GET", KEYS, ({ query }: { query: URLSearchParams }) => {
    if (Number(query.get("limit")) > 100) return apiError(400, "invalid_request", "`limit` must be between 1 and 100.", { param: "limit" });
    return query.get("after") ? listed([apiKey({ id: "key_late", name: "late-batch" })]) : listed([apiKey()], "cur_2");
  });
  await renderApp(projectPath("keys"));
  expect(await screen.findByText("late-batch")).toBeInTheDocument();
  expect(screen.getByText("checkout-web")).toBeInTheDocument();
  expect(screen.queryByText(/`limit`|couldn't load/)).not.toBeInTheDocument();
  expect(requests("GET", KEYS).map((r) => [r.query.get("limit"), r.query.get("after")])).toEqual([
    ["1000", null],
    ["100", null],
    ["100", "cur_2"],
  ]);
});
