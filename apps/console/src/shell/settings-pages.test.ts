import { expect, it } from "vitest";
import { ORG_SETTINGS_RIGHTS } from "./pages";
import { ORG_SETTINGS_PAGES } from "./settings-pages";

it("leads to a page of the settings with every right that opens one", () => {
  const rights = new Map(ORG_SETTINGS_PAGES.map((p) => [p.path, p.right]));
  for (const [path, right] of ORG_SETTINGS_RIGHTS) expect(rights.get(path), path).toBe(right);
  expect(new Set(ORG_SETTINGS_RIGHTS.map(([, right]) => right))).toEqual(new Set(ORG_SETTINGS_PAGES.map((p) => p.right)));
});
