import { describe, expect, it } from "vitest";
import { projectColors } from "./project-picture";

const project = (id: string, created_at: string) => ({ id, created_at });

describe("projectColors", () => {
  it("gives every project its own colour, the same in whatever order the list arrives", () => {
    const a = project("proj_a", "2026-01-01T00:00:00Z");
    const b = project("proj_b", "2026-02-01T00:00:00Z");
    const c = project("proj_c", "2026-03-01T00:00:00Z");
    const colors = projectColors([a, b, c]);
    expect(new Set(colors.values()).size).toBe(3);
    expect(projectColors([c, a, b])).toEqual(colors);
  });

  it("keeps the colours of older projects when a new one is created", () => {
    const a = project("proj_z", "2026-01-01T00:00:00Z");
    const b = project("proj_y", "2026-02-01T00:00:00Z");
    const before = projectColors([a, b]);
    const after = projectColors([a, b, project("proj_a", "2026-03-01T00:00:00Z")]);
    expect(after.get("proj_z")).toBe(before.get("proj_z"));
    expect(after.get("proj_y")).toBe(before.get("proj_y"));
  });

  it("keeps the colour of the first project when a second is created", () => {
    const a = project("proj_z", "2026-01-01T00:00:00Z");
    const alone = projectColors([a]);
    expect([...alone.keys()]).toEqual(["proj_z"]);
    expect(projectColors([a, project("proj_y", "2026-02-01T00:00:00Z")]).get("proj_z")).toBe(alone.get("proj_z"));
  });

  it("is empty while the projects load", () => {
    expect(projectColors(undefined).size).toBe(0);
  });
});
