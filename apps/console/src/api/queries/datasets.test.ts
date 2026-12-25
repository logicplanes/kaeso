import { expect, it } from "vitest";
import { queryClient } from "~/query";
import { ORG, PROJECT } from "~/test/fixtures";
import { on, page, requests } from "~/test/network";
import { datasetsQuery } from "./datasets";

it("lists every dataset of a project, archived ones too, past the first page", async () => {
  on("GET", "orgs/:org/projects/:project/datasets", ({ query }: { query: URLSearchParams }) =>
    query.get("after") ? page([{ id: "ds_late" }]) : page([{ id: "ds_first" }], "cur_2"),
  );
  const datasets = await queryClient.fetchQuery(datasetsQuery(ORG, PROJECT));
  expect(datasets.map((d) => d.id)).toEqual(["ds_first", "ds_late"]);
  expect(requests("GET", "orgs/:org/projects/:project/datasets").map((r) => [r.query.get("include_archived"), r.query.get("after")])).toEqual([
    ["true", null],
    ["true", "cur_2"],
  ]);
});
