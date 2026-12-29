import { describe, expect, it } from "vitest";
import { fitting } from "./fitting-tabs";

const ALL = ["projects", "models", "members", "providers"];
const at = (room: number, chosen = "projects") => fitting(ALL, chosen, () => 100, room);

describe("the tabs a bar has room for", () => {
  it("are the first ones, each whole", () => {
    expect(at(Infinity)).toEqual(ALL);
    expect(at(399)).toEqual(["projects", "models", "members"]);
    expect(at(210)).toEqual(["projects", "models"]);
  });

  it("always hold the chosen one, in its place", () => {
    expect(at(210, "providers")).toEqual(["projects", "providers"]);
    expect(at(40, "members")).toEqual(["members"]);
  });
});
