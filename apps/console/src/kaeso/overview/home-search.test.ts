import { expect, it } from "vitest";
import { homeSearch } from "./home-search";

it("takes the period and figure an overview knows from its address, and nothing else", () => {
  expect(homeSearch({ period: "30d", metric: "cost", by: "day" })).toEqual({ period: "30d", metric: "cost" });
  expect(homeSearch({ period: "90d", metric: "tools" })).toEqual({});
});
