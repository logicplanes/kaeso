import { expect, it } from "vitest";
import { usageRow } from "~/test/fixtures/org";
import { keepWithin } from "./keep-within";

it("keeps the last period's rows for the same project and grouping only", () => {
  const key = (project: string, from: string, groupBy: string) => ["orgs", "org_a", "projects", project, "usage", { from, groupBy }];
  const rows = [usageRow("2026-11-01")];
  const keep = keepWithin(key("proj_a", "2026-11-08", "day"), "day");
  expect(keep(rows, { queryKey: key("proj_a", "2026-11-01", "day") })).toBe(rows);
  expect(keep(rows, { queryKey: key("proj_b", "2026-11-01", "day") })).toBeUndefined();
  expect(keep(rows, { queryKey: key("proj_a", "2026-11-01", "model") })).toBeUndefined();
  expect(keep(undefined, undefined)).toBeUndefined();
});
