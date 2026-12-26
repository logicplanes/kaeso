import { describe, expect, it } from "vitest";
import { queryClient } from "~/query";
import { ORG, PROJECT } from "~/test/fixtures";
import { preview, searchHit } from "~/test/fixtures/project";
import { apiError, on, requests } from "~/test/network";
import { modelPreviewQuery, modelSearchQuery, newestModelsQuery } from "./models";

describe("searching KPMR", () => {
  it("sends the words, provider and deprecated choice, and leaves out empty words", async () => {
    on("GET", "orgs/:org/projects/:project/models/search", { data: [searchHit()], has_more: false, total: 1, not_in_catalogue: 1 });
    expect((await queryClient.fetchQuery(modelSearchQuery(ORG, PROJECT, { q: "sonnet", provider: "anthropic", include_deprecated: true }))).total).toBe(1);
    await queryClient.fetchQuery(modelSearchQuery(ORG, PROJECT, { q: "", provider: "openai", include_deprecated: false }));
    expect(requests("GET", "orgs/:org/projects/:project/models/search").map((r) => Object.fromEntries(r.query))).toEqual([
      { q: "sonnet", provider: "anthropic", include_deprecated: "true", limit: "50" },
      { provider: "openai", include_deprecated: "false", limit: "50" },
    ]);
  });
});

describe("the newest models", () => {
  it("come first, and those without a release date last", async () => {
    const hits = [
      searchHit({ model_id: "undated", release_date: null }),
      searchHit({ model_id: "older", release_date: "2025-08-07" }),
      searchHit({ model_id: "undated-too", release_date: null }),
      searchHit({ model_id: "newest", release_date: "2026-10-01" }),
    ];
    on("GET", "orgs/:org/projects/:project/models/search", { data: hits, has_more: false, total: 4, not_in_catalogue: 4 });
    const found = await queryClient.fetchQuery(newestModelsQuery(ORG, PROJECT));
    expect(found.map((m) => m.model_id)).toEqual(["newest", "older", "undated", "undated-too"]);
  });
});

describe("previewing a model", () => {
  it("has no preview for a model KPMR doesn't list", async () => {
    on("GET", "orgs/:org/projects/:project/models/preview", apiError(404, "not_found", "KPMR doesn't list it."));
    expect(await queryClient.fetchQuery(modelPreviewQuery(ORG, PROJECT, "openai", "gpt-unknown"))).toBeNull();
  });

  it("returns the preview, and fails with the API's message otherwise", async () => {
    on("GET", "orgs/:org/projects/:project/models/preview", preview());
    expect(await queryClient.fetchQuery(modelPreviewQuery(ORG, PROJECT, "anthropic", "claude-sonnet-4-5"))).toEqual(preview());
    on("GET", "orgs/:org/projects/:project/models/preview", apiError(400, "invalid_request", "Name a provider."));
    await expect(queryClient.fetchQuery(modelPreviewQuery(ORG, PROJECT, "", "x"))).rejects.toThrow("Name a provider.");
  });
});
