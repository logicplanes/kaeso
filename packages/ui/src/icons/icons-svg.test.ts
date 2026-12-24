import { describe, expect, it } from "vitest";
import { iconSvg } from "../../scripts/icons-svg.mjs";
import { Icon } from "../components/icon/icon.js";
import { icons } from "./vocabulary.js";

describe("icons as SVG files", () => {
  it("stand alone: a namespace, a size and black lines, without the page's color or classes", () => {
    for (const icon of Object.values(icons)) {
      const svg = iconSvg(Icon, icon);
      expect(svg).toMatch(/^<svg xmlns="http:\/\/www\.w3\.org\/2000\/svg" width="16" height="16" viewBox="0 0 16 16"/);
      expect(svg).not.toMatch(/currentColor|class=|aria-/);
    }
  });

  it("have a filled form", () => {
    expect(iconSvg(Icon, icons.security, { filled: true })).toContain('<g fill="#000"');
  });
});
