import * as taso from "@logicplanes/taso-tokens";

type Mode = { light: string; dark: string };
const mode = (light: string, dark: string): Mode => ({ light, dark });

export const art = {
  grounds: {
    paper: { fill: "#f1ece2", text: "#141414" },
    ink: { fill: "#1c1c22", text: "#f7f5f0" },
  },
  palettes: [
    { name: "bauhaus", ground: "paper", colors: ["#e4572e", "#f3a712", "#29335c", "#669bbc"] },
    { name: "harbor", ground: "paper", colors: ["#d1495b", "#edae49", "#00798c", "#30638e"] },
    { name: "terrace", ground: "paper", colors: ["#264653", "#2a9d8f", "#e9c46a", "#e76f51"] },
    { name: "orchard", ground: "paper", colors: ["#bc4b51", "#5b8e7d", "#f4a259", "#8cb369"] },
    { name: "kiln", ground: "paper", colors: ["#0f4c5c", "#e36414", "#fb8b24", "#9a031e"] },
    { name: "riso", ground: "paper", colors: ["#ff48b0", "#0078bf", "#ffe800", "#00a95c"] },
    { name: "signal", ground: "ink", colors: ["#ff4f3f", "#ffd23f", "#3bceac", "#f7f5f0"] },
    { name: "arcade", ground: "ink", colors: ["#f72585", "#7209b7", "#4cc9f0", "#f7f5f0"] },
    { name: "sunset", ground: "ink", colors: ["#ffbe0b", "#fb5607", "#ff006e", "#3a86ff"] },
    { name: "sorbet", ground: "ink", colors: ["#e9ff70", "#ffd670", "#ff9770", "#ff70a6"] },
    { name: "lagoon", ground: "ink", colors: ["#06d6a0", "#ffd166", "#ef476f", "#118ab2"] },
    { name: "graphite", ground: "ink", colors: ["#f7f5f0", "#a3a3a3", "#525252", "#e5484d"] },
  ],
  // The glow style's light, one ramp per palette, as OKLCH [lightness, chroma, hue] from its deepest tone to its
  // palest: a bloom is lit by the deep end at its rim and the pale end at its heart. The glow draws on `night`.
  night: "#060606",
  glows: [
    {
      name: "meadow",
      stops: [
        [0.6, 0.14, 150],
        [0.67, 0.17, 147],
        [0.76, 0.15, 160],
        [0.85, 0.1, 185],
        [0.93, 0.05, 200],
      ],
    },
    {
      name: "ocean",
      stops: [
        [0.52, 0.19, 268],
        [0.62, 0.19, 258],
        [0.72, 0.15, 245],
        [0.83, 0.1, 232],
        [0.92, 0.05, 220],
      ],
    },
    {
      name: "tangerine",
      stops: [
        [0.6, 0.2, 30],
        [0.69, 0.19, 45],
        [0.78, 0.15, 62],
        [0.86, 0.1, 72],
        [0.92, 0.05, 25],
      ],
    },
    {
      name: "lavender",
      stops: [
        [0.5, 0.19, 270],
        [0.62, 0.17, 280],
        [0.74, 0.13, 292],
        [0.84, 0.08, 285],
        [0.92, 0.04, 262],
      ],
    },
    {
      name: "sky",
      stops: [
        [0.6, 0.16, 250],
        [0.7, 0.15, 238],
        [0.8, 0.12, 225],
        [0.88, 0.1, 200],
        [0.93, 0.05, 215],
      ],
    },
    {
      name: "coral",
      stops: [
        [0.62, 0.2, 25],
        [0.7, 0.18, 10],
        [0.77, 0.14, 355],
        [0.85, 0.09, 350],
        [0.92, 0.04, 30],
      ],
    },
    {
      name: "lagoon",
      stops: [
        [0.55, 0.11, 195],
        [0.65, 0.13, 188],
        [0.75, 0.12, 182],
        [0.85, 0.08, 188],
        [0.93, 0.04, 200],
      ],
    },
    {
      name: "citrus",
      stops: [
        [0.66, 0.19, 40],
        [0.74, 0.17, 55],
        [0.82, 0.16, 75],
        [0.88, 0.13, 92],
        [0.94, 0.06, 96],
      ],
    },
    {
      name: "orchid",
      stops: [
        [0.48, 0.18, 330],
        [0.6, 0.16, 320],
        [0.72, 0.12, 306],
        [0.82, 0.08, 330],
        [0.91, 0.04, 348],
      ],
    },
    {
      name: "indigo",
      stops: [
        [0.45, 0.2, 275],
        [0.56, 0.2, 268],
        [0.68, 0.15, 262],
        [0.8, 0.09, 255],
        [0.91, 0.04, 250],
      ],
    },
    {
      name: "dawn",
      stops: [
        [0.58, 0.2, 38],
        [0.67, 0.18, 20],
        [0.72, 0.15, 355],
        [0.8, 0.1, 330],
        [0.9, 0.05, 315],
      ],
    },
    {
      name: "rose",
      stops: [
        [0.55, 0.2, 0],
        [0.65, 0.18, 355],
        [0.75, 0.13, 350],
        [0.85, 0.08, 345],
        [0.93, 0.04, 340],
      ],
    },
  ],
} as const;

// A release's accent: one hue per release (from its artwork's light), drawn at these OKLCH lightness and chroma
// values, with an alpha where it lies over the surface. Light mode tints a light card; dark mode lights a dark one.
export const releaseAccent = {
  glow: { light: [0.9, 0.06, 1], dark: [0.55, 0.16, 0.9] },
  square: { light: [0.62, 0.14, 0.12], dark: [0.86, 0.06, 0.07] },
  edge: { light: [0.55, 0.15, 0.24], dark: [0.92, 0.04, 0.2] },
} as const;

export const tokenKindSeries = { input: 1, output: 3, cacheRead: 1, cacheWrite: 2, reasoning: 5 } as const;

export const tokenKindTint: Partial<Record<keyof typeof tokenKindSeries, true>> = { cacheRead: true };

export const providerMark = {
  // The edge over a picture that fills its tile: on white and on black it is the line around every other tile.
  edge: mode("oklch(0 0 0 / 0.1)", "oklch(1 0 0 / 0.165)"),
  "amazon-bedrock-layers": mode("#5c596a", "#b8b2c7"),
  "fal-lens": mode("#275d85", "#9ac7ec"),
  "qianfan-sails": mode("#965526", "#e1ab79"),
  // Docker's approved background, for the page that shows its mark.
  "docker-model-runner-ground": mode("#fffdfa", "#101010"),
} as const;

/**
 * Where a dashboard spreads out, by its own width, not the window's: beside an open sidebar or in a narrow app window it
 * stays in one column until each of its columns keeps a cell's title and note whole on one line in German, the longest of
 * the console's languages. Its totals stand in one row from 192px a tab, and two to a row below that.
 */
export const dashboard = {
  columns: { 2: 768, 3: 960, 4: 1024, 5: 1280, 6: 1536, 12: 960 },
  tabs: { 3: 576, 4: 768, 5: 960, 6: 1152 },
  /** From this width of their own, an overview's figures stand in one row, each with its change; under it two by two. */
  figures: 640,
  /** Narrower than this, a ranking's row with a change leaves its share to the bar, so the name keeps its room. */
  ranking: 400,
} as const;

export const row = {
  ...taso.row,
  settings: 60,
  palette: 32,
} as const;

export const radius = {
  ...taso.radius,
  /** @deprecated Use `dialog`, the same corner; the next minor release removes it. */
  palette: taso.radius.dialog,
} as const;

export const width = {
  ...taso.width,
  // A summary under a title: about 70 characters of Inter a line, where 68ch ran to 90.
  summary: "52ch",
  settings: 760,
  menuMin: 220,
  menuMax: 360,
  palette: 640,
  fieldLabel: 240,
  aside: 320,
  picker: 480,
  // From here two tiles beside each other hold a name such as OpenRouter in one piece.
  tilePair: 288,
  settingsRow: 480,
  cellSm: 208,
  cellMd: 320,
  cellLg: 512,
} as const;

export const shadow = {
  ...taso.shadow,
  composer: mode("inset 0 0 0 1px var(--k-line-field)", "inset 0 0 0 1px var(--k-line-field)"),
  "composer-hover": mode("inset 0 0 0 1px var(--k-line-field-hover)", "inset 0 0 0 1px var(--k-line-field-hover)"),
} as const;
