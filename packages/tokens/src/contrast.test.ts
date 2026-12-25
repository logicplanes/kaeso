import { describe, expect, it } from "vitest";
import { code, dangerFill, diff, neutral, providerMark, semantic, shadow, swatchInk, swatches, viz } from "./tokens.js";

type Rgb = readonly [number, number, number];
type Mode = "light" | "dark";
const MODES: readonly Mode[] = ["light", "dark"];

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

function lightness(hex: string): number {
  const colour = rgb(hex);
  if (!colour) throw new Error(`${hex} is not a #rrggbb colour`);
  const y = luminance(colour);
  return y > 216 / 24389 ? 116 * Math.cbrt(y) - 16 : (24389 / 27) * y;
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

const surfaces = ["bg-panel", "bg-chrome", "bg-side", "bg-raised", "fill-1", "fill-2"] as const;
const neutralRules: readonly (readonly [keyof typeof neutral, keyof typeof neutral, number])[] = [
  ...(["text", "text-secondary"] as const).flatMap((fg) => surfaces.map((bg) => [fg, bg, 4.5] as const)),
  ...surfaces.map((bg) => ["text-tertiary", bg, 4.5] as const),
  ...(["text", "text-secondary"] as const).flatMap((fg) => (["item-hover", "item-pressed"] as const).map((bg) => [fg, bg, 4.5] as const)),
  ...(["ink", "ink-hover", "ink-pressed"] as const).map((bg) => ["on-ink", bg, 4.5] as const),
  ...(["text", "text-secondary"] as const).flatMap((fg) => (["raised-hover", "raised-pressed"] as const).map((bg) => [fg, bg, 4.5] as const)),
  ["toast-fg", "toast-bg", 4.5],
  ["toast-fg-secondary", "toast-bg", 4.5],
  ["focus", "bg-panel", 3],
  ["line-strong", "bg-panel", 1.3],
  ...(["line-field", "line-field-hover"] as const).flatMap((edge) => surfaces.map((bg) => [edge, bg, 3] as const)),
  ...(["item-hover", "item-pressed"] as const).map((row) => ["line-field", row, 3] as const),
];
const stateSteps: readonly (readonly [keyof typeof neutral, keyof typeof neutral])[] = [
  ["ink", "ink-hover"],
  ["ink-hover", "ink-pressed"],
  ["bg-raised", "raised-hover"],
  ["raised-hover", "raised-pressed"],
  ["bg-panel", "fill-1"],
  ["fill-1", "fill-2"],
  ["fill-2", "fill-3"],
];
const offThumbRules: readonly (readonly [keyof typeof neutral, keyof typeof neutral, number])[] = (["bg-panel", "bg-raised"] as const).map(
  (bg) => ["line-field", bg, 3] as const,
);

describe.each(MODES)("contrast in %s mode", (mode) => {
  it.each(neutralRules)("%s on %s reaches %d:1", (fg, bg, min) => {
    expect(ratio(neutral[fg][mode], neutral[bg][mode])).toBeGreaterThanOrEqual(min);
  });

  it.each([
    ["text-secondary", 60],
    ["text-tertiary", 45],
  ] as const)("%s reaches APCA Lc %d on the panel, so small text never feels faint", (role, min) => {
    expect(apca(neutral[role][mode], neutral["bg-panel"][mode])).toBeGreaterThanOrEqual(min);
  });

  it.each(stateSteps)("%s and %s are at least 3 L* apart, so the state change is visible", (from, to) => {
    expect(Math.abs(lightness(neutral[from][mode]) - lightness(neutral[to][mode]))).toBeGreaterThanOrEqual(3);
  });

  it.each(Object.keys(semantic) as (keyof typeof semantic)[])("%s text is readable on every surface and its tint", (role) => {
    const text = semantic[role].text[mode];
    for (const bg of ["bg-panel", "bg-raised", "fill-1", "fill-2"] as const) {
      expect(ratio(text, neutral[bg][mode]), `${role} on ${bg}`).toBeGreaterThanOrEqual(4.5);
    }
    const tint = rgb(semantic[role].tint[mode]);
    if (tint) expect(contrast(rgb(text) ?? tint, tint)).toBeGreaterThanOrEqual(4.5);
  });

  it.each([
    ["added", "success"],
    ["removed", "danger"],
  ] as const)("code on a %s diff line and its changed words stays readable", (kind, role) => {
    const { line, word } = diff[kind];
    const code = [neutral.text[mode], semantic.info.text[mode], semantic.warning.text[mode]];
    for (const fg of [...code, neutral["text-secondary"][mode], neutral["text-tertiary"][mode], semantic[role].text[mode]]) {
      expect(ratio(fg, line[mode]), `${fg} on the ${kind} line`).toBeGreaterThanOrEqual(4.5);
    }
    for (const fg of code) expect(ratio(fg, word[mode]), `${fg} on ${kind} words`).toBeGreaterThanOrEqual(4.5);
    expect(ratio(word[mode], line[mode]), `${kind} words stand out from their line`).toBeGreaterThanOrEqual(1.25);
  });

  it.each(Object.keys(code) as (keyof typeof code)[])("code colour %s is readable on every surface a code block sits on and on diff lines", (role) => {
    const fg = code[role][mode];
    for (const bg of ["bg-panel", "bg-raised", "fill-1", "fill-2"] as const) {
      expect(ratio(fg, neutral[bg][mode]), `${role} on ${bg}`).toBeGreaterThanOrEqual(4.5);
    }
    for (const kind of ["added", "removed"] as const) {
      expect(ratio(fg, diff[kind].line[mode]), `${role} on the ${kind} line`).toBeGreaterThanOrEqual(4.5);
      // DiffView shows a comment inside a changed word in the text colour, so only the other roles must read on the word's fill.
      if (role !== "comment") expect(ratio(fg, diff[kind].word[mode]), `${role} on ${kind} words`).toBeGreaterThanOrEqual(4.5);
    }
  });

  it("gives every kind of code its own colour and keeps comments and punctuation quieter than code", () => {
    const hues = (["keyword", "string", "constant", "function", "type", "property", "attribute"] as const).map((role) => code[role][mode]);
    expect(new Set(hues).size).toBe(hues.length);
    for (const quiet of ["comment", "punctuation"] as const) {
      expect(ratio(code[quiet][mode], neutral["fill-1"][mode])).toBeLessThan(ratio(neutral.text[mode], neutral["fill-1"][mode]));
    }
  });

  it("white reads on the danger fill", () => {
    expect(ratio("#ffffff", dangerFill[mode])).toBeGreaterThanOrEqual(4.5);
  });

  it.each(viz.map((v) => [v.name, v] as const))("chart colour %s stands out from the panel", (_, colour) => {
    expect(ratio(colour[mode], neutral["bg-panel"][mode])).toBeGreaterThanOrEqual(3);
    expect(ratio(colour[mode], neutral["fill-1"][mode])).toBeGreaterThanOrEqual(3);
  });

  it.each(swatches.map((v) => [v.name, v] as const))("swatch %s stands out from the panel, the quiet fill and the sidebar", (_, colour) => {
    expect(ratio(colour[mode], neutral["bg-panel"][mode])).toBeGreaterThanOrEqual(3);
    expect(ratio(colour[mode], neutral["fill-1"][mode])).toBeGreaterThanOrEqual(3);
    expect(ratio(colour[mode], neutral["bg-chrome"][mode])).toBeGreaterThanOrEqual(3);
  });

  it.each(swatches.map((v, i) => [v.name, v, swatchInk[i]] as const))("the letter on %s tiles keeps 4.5:1", (_, colour, ink) => {
    expect(ink).toBeDefined();
    expect(ratio(ink![mode], colour[mode])).toBeGreaterThanOrEqual(4.5);
  });
});

// The Linux Foundation's trademark policy wants OpenTelemetry's logo in its official orange and blue, and the owners who
// allowed Kaeso their marks allowed them unchanged, so these keep their colours; the name beside a mark says the same in words.
// Kaeso's own drawings take colours that stand out on both tiles.
const EXACT = ["opentelemetry", "cartesia", "docker-model-runner", "siliconflow", "standardcompute", "xinference"];
const exact = (token: string) => EXACT.some((owner) => token === owner || token.startsWith(`${owner}-`));
const recoloured = Object.entries(providerMark).filter(([token]) => !exact(token));

it.each(recoloured)("provider mark colour %s stands out from white in light mode and from its tile in dark mode", (_, colour) => {
  expect(ratio(colour.light, neutral["bg-raised"].light)).toBeGreaterThanOrEqual(3);
  expect(ratio(colour.dark, neutral["fill-1"].dark)).toBeGreaterThanOrEqual(3);
});

// WCAG 2's ratio overstates dark colours on black: a deep violet at 3:1 nearly disappears on the dark tile, so the marks also need APCA Lc 35 there (Lc 45 on the light tile, where every mark already reaches it).
it.each(recoloured)("provider mark colour %s is legible on its tile in both themes", (_, colour) => {
  expect(apca(colour.light, neutral["fill-1"].light)).toBeGreaterThanOrEqual(45);
  expect(apca(colour.dark, neutral["fill-1"].dark)).toBeGreaterThanOrEqual(35);
});

it("keeps OpenTelemetry's official orange and blue in both themes", () => {
  expect(providerMark["opentelemetry-orange"]).toEqual({ light: "#f5a800", dark: "#f5a800" });
  expect(providerMark["opentelemetry-blue"]).toEqual({ light: "#425cc7", dark: "#425cc7" });
});

it("keeps the colours of the marks whose owners allowed them, the same in both themes, and Docker's in pairs it approves", () => {
  const same = (hex: string) => ({ light: hex, dark: hex });
  expect(providerMark.cartesia).toEqual(same("#309d4b"));
  expect(providerMark.siliconflow).toEqual(same("#6e29f5"));
  expect(providerMark.standardcompute).toEqual(same("#e2c07f"));
  expect(providerMark["xinference-orange"]).toEqual(same("#e9a85e"));
  expect(providerMark["xinference-pink"]).toEqual(same("#f52b76"));
  expect(providerMark["xinference-violet"]).toEqual(same("#6a0cf5"));
  expect(providerMark["xinference-lilac"]).toEqual(same("#ab66f3"));
  expect(providerMark["docker-model-runner"]).toEqual({ light: "#101010", dark: "#fffdfa" });
  expect(providerMark["docker-model-runner-ground"]).toEqual({ light: "#fffdfa", dark: "#101010" });
});

describe.each(MODES)("the off switch in %s mode", (mode) => {
  it.each(offThumbRules)("draws its thumb in %s, which stands out from %s by %d:1", (fg, bg, min) => {
    expect(ratio(neutral[fg][mode], neutral[bg][mode])).toBeGreaterThanOrEqual(min);
  });
});

it("draws select and date triggers with the same ring as text inputs", () => {
  expect(shadow.selector).toEqual(shadow.field);
  expect(shadow["selector-hover"]).toEqual(shadow["field-hover"]);
});

it("refuses colours that are not #rrggbb", () => {
  expect(() => ratio("rgb(0 0 0)", "#ffffff")).toThrow("not a #rrggbb colour");
});
