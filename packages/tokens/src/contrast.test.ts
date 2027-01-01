import { expect, it } from "vitest";
import { neutral } from "@logicplanes/taso-tokens";
import { providerMark } from "./tokens.js";

type Rgb = readonly [number, number, number];

function rgb(hex: string): Rgb | undefined {
  const match = /^#([0-9a-f]{6})$/i.exec(hex);
  if (!match?.[1]) return undefined;
  const value = match[1];
  return [0, 2, 4].map((i) => parseInt(value.slice(i, i + 2), 16) / 255) as unknown as Rgb;
}

function luminance([r, g, b]: Rgb): number {
  const linear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  return 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
}

function contrast(a: Rgb, b: Rgb): number {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (high + 0.05) / (low + 0.05);
}

function apca(text: string, background: string): number {
  const screen = (hex: string) => {
    const colour = rgb(hex);
    if (!colour) throw new Error(`${hex} is not a #rrggbb colour`);
    const [r, g, b] = colour.map((c) => c ** 2.4) as unknown as Rgb;
    const y = 0.2126729 * r + 0.7151522 * g + 0.072175 * b;
    return y > 0.022 ? y : y + (0.022 - y) ** 1.414;
  };
  const [t, b] = [screen(text), screen(background)];
  const contrast = b > t ? (b ** 0.56 - t ** 0.57) * 1.14 : (b ** 0.65 - t ** 0.62) * 1.14;
  return Math.abs(contrast) < 0.1 ? 0 : Math.abs(contrast) * 100 - 2.7;
}

function ratio(foreground: string, background: string): number {
  const fg = rgb(foreground);
  const bg = rgb(background);
  if (!fg || !bg) throw new Error(`${foreground} or ${background} is not a #rrggbb colour`);
  return contrast(fg, bg);
}

// Owners' marks keep their own colours; the name beside a mark says the same in words.
// Kaeso's own drawings take colours that stand out on both tiles.
const EXACT = ["edge", "docker-model-runner-ground"];
const recoloured = Object.entries(providerMark).filter(([token]) => !EXACT.includes(token));

it.each(recoloured)("provider mark colour %s stands out from white in light mode and from its tile in dark mode", (_, colour) => {
  expect(ratio(colour.light, neutral["bg-raised"].light)).toBeGreaterThanOrEqual(3);
  expect(ratio(colour.dark, neutral["fill-1"].dark)).toBeGreaterThanOrEqual(3);
});

// WCAG 2's ratio overstates dark colours on black: a deep violet at 3:1 nearly disappears on the dark tile, so the marks also need APCA Lc 35 there (Lc 45 on the light tile, where every mark already reaches it).
it.each(recoloured)("provider mark colour %s is legible on its tile in both themes", (_, colour) => {
  expect(apca(colour.light, neutral["fill-1"].light)).toBeGreaterThanOrEqual(45);
  expect(apca(colour.dark, neutral["fill-1"].dark)).toBeGreaterThanOrEqual(35);
});

it("keeps Docker's background in the pair it approves", () => {
  expect(providerMark["docker-model-runner-ground"]).toEqual({ light: "#fffdfa", dark: "#101010" });
});

it("refuses colours that are not #rrggbb", () => {
  expect(() => ratio("rgb(0 0 0)", "#ffffff")).toThrow("not a #rrggbb colour");
});
