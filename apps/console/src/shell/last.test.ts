import { describe, expect, it } from "vitest";
import { AREAS_KEY } from "./areas";
import { lastProject, writeLast } from "./last";

describe("the project last used in an organization", () => {
  it("is the last place's, or the one the organization was left in", () => {
    window.localStorage.setItem(AREAS_KEY, JSON.stringify({ org_a: { project: "proj_left/logs" }, org_b: { project: "" }, org_c: null }));
    writeLast({ org: "org_a", project: "proj_last" });
    expect(lastProject("org_a")).toBe("proj_last");
    writeLast({ org: "org_a" });
    expect(lastProject("org_a")).toBe("proj_left");
    expect(lastProject("org_b"), "left without a project").toBeUndefined();
    expect(lastProject("org_c")).toBeUndefined();
    expect(lastProject(undefined)).toBeUndefined();
  });
});
