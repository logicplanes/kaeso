import { describe, expect, it } from "vitest";
import { SWATCHES } from "@logicplanes/kaeso-ui";
import { projectColors } from "./project-picture";

const project = (id: string, created_at: string, avatar_url: string | null = null) => ({ id, created_at, avatar_url });
const a = project("proj_z", "2026-01-01T00:00:00Z");
const b = project("proj_y", "2026-02-01T00:00:00Z");
const c = project("proj_x", "2026-03-01T00:00:00Z");

describe("projectColors", () => {
  it("gives projects the swatches in the order they were created, whatever order the list arrives in", () => {
    const colors = projectColors([c, a, b]);
    expect([...colors]).toEqual([
      ["proj_z", SWATCHES[0]],
      ["proj_y", SWATCHES[1]],
      ["proj_x", SWATCHES[2]],
    ]);
    expect(projectColors([b, c, a])).toEqual(colors);
  });

  it("keeps every colour when a project is created, and a lone project's when a second arrives", () => {
    expect(projectColors([a]).get("proj_z")).toBe(SWATCHES[0]);
    const before = projectColors([a, b]);
    const after = projectColors([a, b, project("proj_a", "2026-04-01T00:00:00Z")]);
    expect(after.get("proj_z")).toBe(before.get("proj_z"));
    expect(after.get("proj_y")).toBe(before.get("proj_y"));
    expect(after.get("proj_a")).toBe(SWATCHES[2]);
  });

  it("starts the swatches over after the tenth project", () => {
    const many = Array.from({ length: 12 }, (_, i) => project(`proj_${i}`, `2026-01-${String(i + 1).padStart(2, "0")}T00:00:00Z`));
    const colors = projectColors(many);
    expect(colors.get("proj_10")).toBe(SWATCHES[0]);
    expect(colors.get("proj_11")).toBe(SWATCHES[1]);
  });

  it("gives a project with a picture the free swatch nearest the picture's colour, and its place's swatch until the picture is measured", () => {
    const pictured = project("proj_y", "2026-02-01T00:00:00Z", "/avatars/y");
    expect(projectColors([a, pictured, c]).get("proj_y")).toBe(SWATCHES[1]);
    const teal = projectColors([a, pictured, c], (url) => (url === "/avatars/y" ? [20, 150, 140] : undefined));
    expect(teal.get("proj_y")).not.toBe(SWATCHES[1]);
    expect(teal.get("proj_y")).not.toBe(teal.get("proj_x"));
    expect(teal.get("proj_z")).toBe(SWATCHES[0]);
    expect(teal.get("proj_x")).toBe(SWATCHES[2]);
    const orange = projectColors([b, project("proj_w", "2026-01-15T00:00:00Z", "/avatars/w")], () => [234, 88, 12]);
    expect(orange.get("proj_y")).toBe(SWATCHES[1]);
    expect(orange.get("proj_w")).not.toBe(SWATCHES[1]);
    const free = projectColors([b, project("proj_w", "2026-01-15T00:00:00Z", "/avatars/w")], () => [37, 99, 235]);
    expect(free.get("proj_w")).toBe(SWATCHES[0]);
  });

  it("keeps a grey picture on its place's swatch", () => {
    expect(projectColors([a, project("proj_y", "2026-02-01T00:00:00Z", "/avatars/y")], () => [120, 120, 120]).get("proj_y")).toBe(SWATCHES[1]);
  });

  it("is empty while the projects load", () => {
    expect(projectColors(undefined).size).toBe(0);
  });
});
