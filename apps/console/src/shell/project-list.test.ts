import { expect, it } from "vitest";
import { project } from "~/test/fixtures";
import { shownProjects } from "./project-list";

const many = Array.from({ length: 24 }, (_, i) => project({ id: `proj_${i}`, name: `Project ${String(i).padStart(2, "0")}` }));
const shown = (pinned: string[], recent: string[]) => shownProjects(many, pinned, recent, 20).map((p) => p.id);

it("lists five of many projects: the pinned ones, those opened last, then by name", () => {
  expect(shown(["proj_9"], ["proj_20", "proj_4"])).toEqual(["proj_9", "proj_20", "proj_4", "proj_0", "proj_1"]);
});

it("lists every pinned project, also more than five, and none that is gone", () => {
  const pinned = [23, 22, 21, 20, 19, 18].map((i) => `proj_${i}`);
  expect(shown([...pinned, "proj_gone"], [])).toEqual(pinned);
});
