import { describe, expect, it } from "vitest";
import { boardSearch, ORG_SPLITS, PROJECT_SPLITS, splitAt, splitOr } from "./address";
import { intoOf } from "./into";
import { movedView } from "./moved";
import { requestsOf } from "./requests";

const PERIOD = { from: "2026-10-01", to: "2026-10-14" };

describe("the addresses of Analytics", () => {
  it("name the split in the path, the first without a name", () => {
    expect([splitAt(undefined, ORG_SPLITS), splitAt("models", ORG_SPLITS), splitAt("provider-keys", ORG_SPLITS)]).toEqual(["project", "model", "billed_to"]);
    expect([splitAt(undefined, PROJECT_SPLITS), splitAt("keys", PROJECT_SPLITS), splitAt("projects", PROJECT_SPLITS)]).toEqual(["model", "key", undefined]);
    expect(splitAt("failures", ORG_SPLITS)).toBe("error_kind");
    expect([splitOr("models", ORG_SPLITS), splitOr("weather", ORG_SPLITS), splitOr("weather", PROJECT_SPLITS)]).toEqual(["model", "project", "model"]);
  });

  it("read what the board shows, and nothing that isn't one of its words", () => {
    const all = { period: "90d", metric: "errors", open: "proj_1", into: "member", at: "2026-10-05", before: true, view: "list" };
    expect(boardSearch(all)).toEqual(all);
    expect(boardSearch({ metric: "tools", into: "member", at: "yesterday", before: "yes", view: "map", open: "" })).toEqual({});
    expect(boardSearch({ at: "2026-10-05T13:00:00Z" })).toEqual({ at: "2026-10-05T13:00:00Z" });
    expect(boardSearch({ at: "2026-10-05T13:20:00Z" })).toEqual({});
  });

  it.each([
    ["reliability", {}, undefined, { metric: "errors" }],
    ["efficiency", {}, undefined, { metric: "tokens", view: "list" }],
    ["breakdown", { by: "model", metric: "cost" }, "models", { metric: "cost" }],
    ["breakdown", { by: "member" }, "members", {}],
    ["breakdown", { by: "project" }, undefined, {}],
    ["breakdown", {}, "provider-keys", {}],
  ])("lead on from an organization's old %s with %j", (view, asked, path, search) => {
    expect(movedView(view, { ...PERIOD, ...asked }, ORG_SPLITS)).toEqual({ view: path, search: { ...PERIOD, ...search } });
  });

  it.each([
    ["reliability", {}, undefined, { metric: "errors" }],
    ["efficiency", {}, undefined, { metric: "tokens", view: "list" }],
    ["breakdown", { by: "route", metric: "tokens" }, "routes", { metric: "tokens" }],
    ["breakdown", { by: "source" }, "sources", {}],
    ["breakdown", { by: "client" }, "apps", {}],
    ["breakdown", { by: "repository" }, "repositories", {}],
    ["breakdown", { by: "branch" }, "branches", {}],
    ["breakdown", { by: "key" }, "keys", {}],
    ["breakdown", { by: "model" }, undefined, {}],
    ["breakdown", { by: "day" }, undefined, {}],
    ["breakdown", {}, undefined, {}],
  ])("lead on from a project's old %s with %j", (view, asked, path, search) => {
    expect(movedView(view, { ...PERIOD, ...asked }, PROJECT_SPLITS)).toEqual({ view: path, search: { ...PERIOD, ...search } });
  });

  it("leave today's addresses alone", () => {
    expect(movedView("models", PERIOD, ORG_SPLITS)).toBeUndefined();
  });

  it("keep what the board is narrowed to, and nothing they don't know", () => {
    expect(boardSearch({ only: { model: "openai/gpt-6.2-sol", colour: "blue", key: "" } })).toEqual({ only: { model: "openai/gpt-6.2-sol" } });
    expect(boardSearch({ only: "model" })).toEqual({});
  });

  it("reach every other split from an open group, but nothing a page doesn't have", () => {
    const all = (x: ReturnType<typeof intoOf>) => [...x.first, ...x.more];
    expect(intoOf("project", undefined).first).toEqual(["model", "member", "key"]);
    expect(all(intoOf("project", undefined))).toEqual(["model", "member", "key", "provider", "billed_to", "route", "source", "client", "repository", "branch"]);
    expect(all(intoOf("model", "proj_1"))).not.toContain("project");
    expect(all(intoOf("model", "proj_1"))).toContain("key");
    expect(all(intoOf("model", undefined))).not.toContain("key");
    expect(all(intoOf("member", undefined))).not.toContain("source");
    expect(all(intoOf("client", undefined))).not.toContain("client");
  });

  it("lead to the requests behind a group, and nowhere where the log can't tell them", () => {
    expect(requestsOf({ project: "proj_1", model: "openai/gpt-6.2-sol", key: "playground" })).toEqual({ model: "openai/gpt-6.2-sol", source: "playground" });
    expect(requestsOf({ branch: "acme/shop:main", error_kind: "rate_limit" })).toEqual({ repository: "acme/shop", branch: "main", error: "rate_limit" });
    expect(requestsOf({ member: "service_account:sa_1" })).toEqual({ member: "sa:sa_1" });
    expect(requestsOf({ member: "user:usr_1", route: "openai_chat:anthropic_messages:anthropic" })).toEqual({
      member: "user:usr_1",
      ingress: "openai_chat",
      egress: "anthropic_messages",
      provider: "anthropic",
    });
    expect(requestsOf({ source: "src_1" })).toEqual({ source_id: "src_1" });
    expect(requestsOf({ source: "gateway" })).toBeUndefined();
    expect(requestsOf({ route: "" })).toBeUndefined();
    expect(requestsOf({ billed_to: "cred_1" })).toBeUndefined();
    expect(requestsOf({ repository: "" })).toBeUndefined();
  });
});
