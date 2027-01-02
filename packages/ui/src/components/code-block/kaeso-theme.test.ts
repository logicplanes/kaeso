import { expect, it } from "vitest";
import { tasoShikiTheme } from "@logicplanes/taso/code-block";
import { kaesoShikiTheme } from "./index.js";

it("keeps its own name, by which an app asks its Shiki for it, over Taso's colours", () => {
  expect(kaesoShikiTheme).toEqual({ ...tasoShikiTheme, name: "kaeso" });
  expect(tasoShikiTheme.name, "another one, so both can be loaded at once").not.toBe("kaeso");
});
