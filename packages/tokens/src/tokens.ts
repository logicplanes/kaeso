import brand from "./brand/tokens.json" with { type: "json" };

type Mode = { light: string; dark: string };
const mode = (light: string, dark: string): Mode => ({ light, dark });

export const neutral = {
  "bg-panel": mode(brand.color.light.canvas, brand.color.dark.canvas),
  "bg-chrome": mode("#f5f5f5", brand.color.dark.surface),
  "bg-raised": mode("#ffffff", "#111111"),
  "fill-1": mode(brand.color.light.muted, brand.color.dark.muted),
  "fill-2": mode("#ebebeb", "#1c1c1c"),
  "fill-3": mode("#e0e0e0", "#262626"),
  "line-subtle": mode("#f0f0f0", "#1f1f1f"),
  line: mode(brand.color.light.border, brand.color.dark.border),
  "line-strong": mode(brand.color.light.borderEmphasized, brand.color.dark.borderEmphasized),
  "line-field": mode("#858585", "#757575"),
  "line-field-hover": mode("#575757", "#9e9e9e"),
  text: mode(brand.color.light.text, brand.color.dark.text),
  "text-secondary": mode(brand.color.light.textSecondary, brand.color.dark.textSecondary),
  "text-tertiary": mode("#696969", "#999999"),
  "text-disabled": mode(brand.color.light.textDisabled, brand.color.dark.textDisabled),
  ink: mode(brand.color.light.ink, brand.color.dark.ink),
  "ink-hover": mode("#262626", "#e0e0e0"),
  "ink-pressed": mode("#1a1a1a", "#d4d4d4"),
  "on-ink": mode(brand.color.light.onStrong, brand.color.dark.onStrong),
  focus: mode(brand.color.light.focus, brand.color.dark.focus),
  overlay: mode("rgb(0 0 0 / 0.24)", "rgb(0 0 0 / 0.72)"),
  "panel-ring": mode(brand.color.light.border, "#1a1a1a"),
  "image-outline": mode("oklch(0 0 0 / 0.1)", "oklch(1 0 0 / 0.1)"),
  "toast-bg": mode("#0a0a0a", "#1c1c1c"),
  scan: mode("#ffffff", "#ffffff"),
  "on-scan": mode("#0a0a0a", "#0a0a0a"),
  "toast-fg": mode("#fafafa", "#fafafa"),
  "toast-fg-secondary": mode("#a3a3a3", "#a3a3a3"),
  "toast-ring": mode("rgb(255 255 255 / 0.06)", "rgb(255 255 255 / 0.09)"),
  "toast-action": mode("rgb(255 255 255 / 0.12)", "rgb(255 255 255 / 0.1)"),
  "toast-action-hover": mode("rgb(255 255 255 / 0.2)", "rgb(255 255 255 / 0.16)"),
  "toast-danger": mode("#f87171", "#f87171"),
  "item-hover": mode("#f5f5f5", "#222222"),
  "item-pressed": mode("#ebebeb", "#2b2b2b"),
  "raised-hover": mode("#f5f5f5", "#1c1c1c"),
  "raised-pressed": mode("#ebebeb", "#262626"),
  "control-on-fill": mode("#ffffff", "#222222"),
  "control-on-fill-hover": mode("#fafafa", "#2b2b2b"),
  "bg-tooltip": mode("#ffffff", "#1c1c1c"),
} as const;

export const semantic = {
  success: { solid: mode("#22c55e", "#22c55e"), text: mode("#166534", "#4ade80"), tint: mode("#f0fdf4", "#18231a") },
  warning: { solid: mode("#f59e0b", "#f59e0b"), text: mode("#92400e", "#fbbf24"), tint: mode("#fffbeb", "#272017") },
  danger: { solid: mode("#ef4444", "#ef4444"), text: mode("#b91c1c", "#f87171"), tint: mode("#fef2f2", "#281918") },
  info: { solid: mode("#3b82f6", "#3b82f6"), text: mode("#1d4ed8", "#60a5fa"), tint: mode("#eff6ff", "#171d28") },
} as const;

export const diff = {
  added: { line: mode("#ebf9ef", "#0a2211"), word: mode("#aeeabf", "#133e26") },
  removed: { line: mode("#fef2f2", "#2a0d0e"), word: mode("#fbcbcb", "#5a1a1c") },
} as const;

export const code = {
  keyword: mode("#6d28d9", "#c4b5fd"),
  string: mode("#166534", "#86efac"),
  constant: mode("#9a3412", "#fdba74"),
  comment: mode("#696969", "#999999"),
  function: mode("#1d4ed8", "#93c5fd"),
  type: mode("#155e75", "#67e8f9"),
  property: mode("#a3157a", "#f9a8d4"),
  tag: mode("#a3157a", "#f9a8d4"),
  attribute: mode("#854d0e", "#fcd34d"),
  variable: mode("#a3157a", "#f9a8d4"),
  punctuation: mode("#595959", "#b3b3b3"),
  inserted: mode("#166534", "#4ade80"),
  deleted: mode("#991b1b", "#fca5a5"),
} as const;

export const dangerFill = mode("#dc2626", "#dc2626");
export const onDanger = mode("#ffffff", "#ffffff");

export const viz = [
  { name: "blue", light: "#3b82f6", dark: "#60a5fa", thin: "#3b82f6" },
  { name: "amber", light: "#cc6d05", dark: "#fbbf24", thin: "#cc6d05" },
  { name: "emerald", light: "#059669", dark: "#34d399", thin: "#059669" },
  { name: "rose", light: "#f43f5e", dark: "#fb7185", thin: "#f43f5e" },
  { name: "violet", light: "#8b5cf6", dark: "#a78bfa", thin: "#8b5cf6" },
  { name: "teal", light: "#0d9488", dark: "#2dd4bf", thin: "#0d9488" },
  { name: "orange", light: "#ea580c", dark: "#fb923c", thin: "#ea580c" },
  { name: "fuchsia", light: "#d946ef", dark: "#e879f9", thin: "#d946ef" },
] as const;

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

// The colours of things people name, such as projects: each keeps its swatch in its tile, its legend entry and its bars.
// Given out in this order, so the first few stand apart for every kind of colour vision: neighbours differ in lightness
// as well as hue, and every colour keeps 3:1 on the panel and the quiet fill in both modes.
export const swatches = [
  { name: "blue", light: "#1d4ed8", dark: "#3b82f6" },
  { name: "orange", light: "#ea580c", dark: "#fb923c" },
  { name: "teal", light: "#0d9488", dark: "#5eead4" },
  { name: "rose", light: "#be123c", dark: "#f43f5e" },
  { name: "fuchsia", light: "#d946ef", dark: "#f0abfc" },
  { name: "emerald", light: "#047857", dark: "#10b981" },
  { name: "violet", light: "#7c3aed", dark: "#a78bfa" },
  { name: "yellow", light: "#a16207", dark: "#fde047" },
  { name: "indigo", light: "#4338ca", dark: "#6366f1" },
  { name: "green", light: "#16a34a", dark: "#86efac" },
] as const;

// WCAG 2 relative luminance of a #rrggbb colour.
function luminance(hex: string): number {
  const linear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  const [r, g, b] = [1, 3, 5].map((i) => linear(parseInt(hex.slice(i, i + 2), 16) / 255)) as [number, number, number];
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}
const contrast = (a: string, b: string) => {
  const [high, low] = [luminance(a), luminance(b)].sort((x, y) => y - x) as [number, number];
  return (high + 0.05) / (low + 0.05);
};
const white = brand.color.light.onStrong;
const black = brand.color.dark.onStrong;
const inkOn = (swatch: string) => (contrast(swatch, white) >= contrast(swatch, black) ? white : black);

// The letter on a swatch's tile: white or black, whichever stands out more from the swatch, so it keeps 4.5:1 in
// both modes. The swatches keep the colours people know; only the letter changes with them.
export const swatchInk = swatches.map((s) => mode(inkOn(s.light), inkOn(s.dark)));

// A release's accent: one hue per release (from its artwork's light), drawn at these OKLCH lightness and chroma
// values, with an alpha where it lies over the surface. Light mode tints a light card; dark mode lights a dark one.
export const releaseAccent = {
  glow: { light: [0.9, 0.06, 1], dark: [0.55, 0.16, 0.9] },
  square: { light: [0.62, 0.14, 0.12], dark: [0.86, 0.06, 0.07] },
  edge: { light: [0.55, 0.15, 0.24], dark: [0.92, 0.04, 0.2] },
} as const;

export const tokenKindSeries = { input: 1, output: 3, cacheRead: 1, cacheWrite: 2, reasoning: 5 } as const;
export const tokenKindTint: Partial<Record<keyof typeof tokenKindSeries, true>> = { cacheRead: true };
export const vizSoft = mode("#a7c7fb", "#3d72b8");

export const providerMark = {
  openai: mode("#000000", "#ffffff"),
  xai: mode("#000000", "#ffffff"),
  "togetherai-magenta": mode("#ef2cc1", "#ef2cc1"),
  "togetherai-lavender": mode("#a488cd", "#caaef5"),
  "togetherai-orange": mode("#fc4c02", "#fc4c02"),
  openrouter: mode("#03080a", "#fcfcfe"),
  claude: mode("#d97757", "#d97757"),
  "opentelemetry-blue": mode("#425cc7", "#687dd2"),
  "opentelemetry-orange": mode("#c68800", "#f5a800"),
  "mistral-yellow": mode("#ffaf01", "#ffaf01"),
  "mistral-amber": mode("#ff8204", "#ff8204"),
  "mistral-orange": mode("#fa500f", "#fa500f"),
  "mistral-red": mode("#e61300", "#e61300"),
  "mistral-crimson": mode("#c4001d", "#c4001d"),
  vercel: mode("#000000", "#ffffff"),
  "cohere-green": mode("#355146", "#6c8a7d"),
  "cohere-lilac": mode("#be7ccf", "#d18ee2"),
  "cohere-coral": mode("#f26b4e", "#ff7759"),
  deepseek: mode("#4d6bfe", "#4d6bfe"),
  groq: mode("#f43e01", "#f43e01"),
  moonshotai: mode("#1783ff", "#1783ff"),
  "alibaba-violet": mode("#4f21ff", "#6e72ff"),
  "alibaba-pink": mode("#d75bfe", "#d75bfe"),
  cerebras: mode("#f05a28", "#f05a28"),
  "minimax-magenta": mode("#e21680", "#ed2889"),
  "minimax-orange": mode("#ff6036", "#ff633a"),
  elevenlabs: mode("#000000", "#ffffff"),
  "google-green": mode("#00ab55", "#00b95c"),
  "google-blue": mode("#3186ff", "#3186ff"),
  "google-yellow": mode("#bd8d03", "#fbbc04"),
  "google-red": mode("#fc413d", "#fc413d"),
  "gemini-agent-platform-blue": mode("#3285ff", "#3285ff"),
  "gemini-agent-platform-red": mode("#fa423f", "#fa423f"),
  "gemini-agent-platform-green": mode("#12aa5b", "#14ba64"),
  "gemini-agent-platform-yellow": mode("#b59007", "#fac70b"),
  nebius: mode("#052b42", "#ffffff"),
  "sambanova-ink": mode("#250e36", "#8d7d9a"),
  "sambanova-violet-1": mode("#412aa0", "#8474d7"),
  "sambanova-violet-2": mode("#4b2fa5", "#8772d9"),
  "sambanova-violet-3": mode("#5431a8", "#8d70da"),
  "sambanova-violet-4": mode("#5e34ad", "#916fdc"),
  "sambanova-violet-5": mode("#6738b2", "#946cde"),
  "sambanova-violet-6": mode("#6f3db7", "#976ae0"),
  "sambanova-violet-7": mode("#7a42bc", "#9d67e2"),
  "sambanova-violet-8": mode("#894ac6", "#a365e3"),
  "sambanova-violet-9": mode("#9852ce", "#a762df"),
  "sambanova-violet-10": mode("#a75bd8", "#ac60dd"),
  "sambanova-lilac": mode("#b57fd8", "#cd90f4"),
  scaleway: mode("#a883dc", "#bf95f9"),
  standardcompute: mode("#be8c2b", "#e2c07f"),
  "cloudflare-ai-gateway-orange": mode("#ff5f08", "#ff5f08"),
  "cloudflare-ai-gateway-amber": mode("#d97d00", "#ff9910"),
  perplexity: mode("#1ba2b4", "#1fb8cd"),
  "deepinfra-navy": mode("#2a3275", "#ffffff"),
  "deepinfra-blue": mode("#5699db", "#5699db"),
  "upstage-lilac": mode("#738dff", "#b0bfff"),
  "upstage-violet": mode("#805cfb", "#8968fb"),
  ionos: mode("#003d8f", "#ffffff"),
  "volcengine-blue": mode("#006eff", "#187cff"),
  "volcengine-cyan": mode("#00a5a5", "#00e5e5"),
  ovhcloud: mode("#000e9c", "#ffffff"),
  "tencent-tokenhub-blue": mode("#006eff", "#187cff"),
  "tencent-tokenhub-sky": mode("#009bf2", "#00a3ff"),
  "tencent-tokenhub-teal": mode("#00a4b4", "#00c8dc"),
  venice: mode("#0e2942", "#f7f5ed"),
  // Fluent's themeSecondary, the next step of Azure's blue, so the mark reads on the dark tile.
  azure: mode("#0078d4", "#2b88d8"),
  // Cartesia's Verdant, which its brand page forbids recolouring; it reads on both tiles.
  cartesia: mode("#309d4b", "#309d4b"),
  // AssemblyAI's logomark as its media kit colours it on light and on dark backgrounds.
  "assemblyai-front": mode("#1d1b16", "#c7c3b2"),
  "assemblyai-back": mode("#777673", "#ffffff"),
  // Amazon Bedrock's service icon as AWS draws it: a white glyph on the teal of its category, which reads on both tiles.
  "amazon-bedrock-teal": mode("#01a88d", "#01a88d"),
  "amazon-bedrock-inner-white": mode("#ffffff", "#ffffff"),
  // fal's app icon: its symbol in white on fal's pink, darkened on light only as far as 3:1 against white.
  "fal-pink": mode("#f25cb3", "#f57ec3"),
  "fal-inner-white": mode("#ffffff", "#ffffff"),
  "qianfan-green": mode("#36a864", "#5bca87"),
  "qianfan-orange": mode("#ec5d3e", "#ec5d3e"),
  "qianfan-blue": mode("#2464f5", "#447bf6"),
  huggingface: mode("#b49000", "#ffd21e"),
  nvidia: mode("#69a500", "#76b900"),
  siliconflow: mode("#6e29f6", "#9163fe"),
  "vllm-yellow": mode("#c68902", "#fdb515"),
  "vllm-blue": mode("#1b98ff", "#30a2ff"),
  "llama-cpp": mode("#ff6202", "#ff8236"),
  tgi: mode("#b49000", "#ffd21e"),
  nim: mode("#69a500", "#76b900"),
  "docker-model-runner": mode("#2496ed", "#2496ed"),
  "xinference-orange": mode("#d7801d", "#e9a85e"),
  "xinference-pink": mode("#f52b76", "#f52b76"),
  "xinference-violet": mode("#6a0cf5", "#9165fe"),
  "xinference-lilac": mode("#ab66f3", "#ab66f3"),
  "jan-hand": mode("#b88600", "#ffc83d"),
  "jan-detail": mode("#b06200", "#f0a030"),
  "jan-lines": mode("#8a8a8a", "#9a9a9a"),
  "lmdeploy-blue": mode("#2b50ff", "#5a76ff"),
  "lmdeploy-violet": mode("#8f6cf5", "#9c8bfe"),
  "lmdeploy-purple": mode("#9a55dd", "#aa5fe6"),
  "lmdeploy-sky": mode("#2e75fe", "#4a8afe"),
  "apodex-blue": mode("#07191e", "#ffffff"),
  "apodex-teal": mode("#0ca6a1", "#0fd9d2"),
  "baichuan-yellow": mode("#c78801", "#fec13e"),
  "baichuan-orange": mode("#ff5f25", "#ff6933"),
  "bytedance-teal": mode("#00a5ad", "#00c8d2"),
  "bytedance-blue": mode("#3c8cff", "#3c8cff"),
  "bytedance-teal-2": mode("#1fa69a", "#78e6dc"),
  "bytedance-blue-2": mode("#325ab4", "#5c80d2"),
  "cognitivecomputations-blue": mode("#6181f6", "#6181f6"),
  "cognitivecomputations-inner-white": mode("#ffffff", "#ffffff"),
  "essentialai-violet": mode("#6a46ac", "#9174c6"),
  "essentialai-violet-2": mode("#31008c", "#9860ff"),
  fishaudio: mode("#7a7a7a", "#858585"),
  "inference-net-blue": mode("#0d121c", "#f8fafc"),
  "inference-net-orange": mode("#ff4405", "#ff4405"),
  "inference-net-yellow": mode("#b78d04", "#fac515"),
  "inference-net-blue-2": mode("#1d98fc", "#53b1fd"),
  "interfaze-teal": mode("#00a791", "#00bfa6"),
  "interfaze-red": mode("#f53e34", "#f53e34"),
  "kt-ink": mode("#231f20", "#ffffff"),
  "kt-red": mode("#ed1c24", "#ef343b"),
  "lightonai-blue": mode("#3ba0c1", "#5ab1cd"),
  "lightonai-blue-2": mode("#4595b2", "#4595b2"),
  meituan: mode("#18ab3a", "#29e154"),
  "microsoft-red": mode("#f25022", "#f25022"),
  "microsoft-blue": mode("#009de5", "#00a4ef"),
  "microsoft-green": mode("#6ea100", "#7fba00"),
  "microsoft-yellow": mode("#c08b00", "#ffb900"),
  mindai: mode("#002bff", "#5975ff"),
  "mixedbread-orange": mode("#ea5a15", "#ea5a15"),
  "mixedbread-red": mode("#ec625f", "#ec6563"),
  "mixedbread-red-2": mode("#ea5738", "#ea5738"),
  "mixedbread-orange-2": mode("#d48105", "#f59d15"),
  "moondream-ink": mode("#000000", "#000000"),
  "moondream-blue": mode("#bdc9d4", "#bdc9d4"),
  "moondream-white": mode("#fafaf9", "#fafaf9"),
  "moondream-red": mode("#f8d9d5", "#f8d9d5"),
  "moondream-white-2": mode("#dddedb", "#dddedb"),
  morph: mode("#75a220", "#99d52a"),
  "pfnet-blue": mode("#009de5", "#ffffff"),
  "pfnet-blue-2": mode("#14126f", "#ffffff"),
  "pfnet-blue-3": mode("#0b318f", "#ffffff"),
  "pixverse-orange": mode("#fe9e58", "#fe9e58"),
  "pixverse-pink": mode("#e470ec", "#e470ec"),
  "pixverse-blue": mode("#442fba", "#442fba"),
  "pixverse-orange-2": mode("#ffa052", "#ffa052"),
  "pixverse-pink-2": mode("#e36cfa", "#e36cfa"),
  poolside: mode("#4137ff", "#b9b6ff"),
  sakana: mode("#e10600", "#f80700"),
  "sdaia-green": mode("#2aa77d", "#33cc99"),
  "sdaia-green-2": mode("#72a321", "#99d633"),
  "sdaia-blue": mode("#273470", "#6e7fcc"),
  "sdaia-blue-2": mode("#009ceb", "#66ccff"),
  "sdaia-blue-3": mode("#6258a6", "#837bb9"),
  "sdaia-orange": mode("#cf8402", "#fdbd4d"),
  "sdaia-red": mode("#ff5f2a", "#ff6633"),
  stability: mode("#a17eff", "#a381ff"),
  "swiss-ai-red": mode("#e20a0a", "#f52222"),
  "swiss-ai-inner-white": mode("#ffffff", "#ffffff"),
  tabbyapi: mode("#c2410c", "#e44c0e"),
  "tencent-blue": mode("#259dd9", "#b3ddf2"),
  "tencent-blue-2": mode("#0053e0", "#2d7bff"),
  "tencent-inner-blue": mode("#2ab9ff", "#2ab9ff"),
  "tencent-inner-white": mode("#ececee", "#ececee"),
  "unbiased-red": mode("#ff5f49", "#ff7764"),
  "unbiased-red-2": mode("#ff563f", "#ff563f"),
  "vidu-teal": mode("#10a795", "#40edd8"),
  "vidu-teal-2": mode("#14a49f", "#38e7e2"),
  "vidu-teal-3": mode("#07a3bd", "#28daf7"),
  "vidu-blue": mode("#00a1c7", "#22d5ff"),
  "vidu-blue-2": mode("#009dd9", "#1abfff"),
  "vidu-blue-3": mode("#0786fe", "#0786fe"),
  "vidu-blue-4": mode("#047ffe", "#047ffe"),
  xiaomi: mode("#f96700", "#ff6900"),
  "xingchen-agi-blue": mode("#4e95d9", "#4e95d9"),
  "xingchen-agi-blue-2": mode("#00479d", "#107dff"),
  "xingchen-agi-inner-white": mode("#ffffff", "#ffffff"),
} as const;

export const type = {
  micro: { size: 11, lineHeight: 14, weight: 500, tracking: 0.01 },
  caption: { size: 12, lineHeight: 16, weight: 500, tracking: 0 },
  small: { size: 13, lineHeight: 18, weight: 400, tracking: 0 },
  body: { size: 14, lineHeight: 20, weight: 400, tracking: 0 },
  "body-lg": { size: 15, lineHeight: 22, weight: 500, tracking: -0.005 },
  "title-sm": { size: 17, lineHeight: 24, weight: 600, tracking: -0.014 },
  title: { size: 20, lineHeight: 26, weight: 600, tracking: -0.022 },
  "title-lg": { size: 28, lineHeight: 32, weight: 600, tracking: -0.032 },
  display: { size: 40, lineHeight: 42, weight: 600, tracking: -0.042 },
  metric: { size: 28, lineHeight: 32, weight: 500, tracking: -0.04 },
} as const;

export const weight = {
  regular: mode("400", "400"),
  medium: mode("500", "480"),
  semibold: mode("600", "580"),
} as const;

export const font = {
  sans: '"Inter Variable", Inter, ui-sans-serif, system-ui, -apple-system, "Segoe UI", sans-serif',
  mono: '"Geist Mono Variable", "Geist Mono", ui-monospace, SFMono-Regular, Menlo, monospace',
  features: '"cv11", "ss01", "ss03"',
} as const;

export const control = {
  xs: { height: 24, padding: 10, icon: 14, gap: 4, text: "caption" },
  sm: { height: 32, padding: 12, icon: 16, gap: 6, text: "body" },
  md: { height: 36, padding: 16, icon: 16, gap: 6, text: "body" },
  lg: { height: 40, padding: 18, icon: 18, gap: 8, text: "body" },
  xl: { height: 48, padding: 22, icon: 20, gap: 8, text: "body-lg" },
} as const;

export const row = {
  list: 44,
  table: 40,
  tableCompact: 36,
  tableComfortable: 48,
  menu: 34,
  menuCoarse: 44,
  sidebar: 36,
  option: 34,
  settings: 64,
  settingsSingle: 56,
  groupHeader: 36,
  palette: 40,
} as const;

export const chrome = { header: 52, toolbar: 48, sidebar: 248, sidebarMin: 232, sidebarMax: 280, rail: 60, inset: 8 } as const;

export const space = [2, 4, 6, 8, 12, 16, 20, 24, 32, 40, 48, 64, 80, 96] as const;

export const lengths = [
  0, 1, 2, 3, 4, 5, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 28, 32, 34, 36, 40, 44, 48, 52, 56, 60, 64, 72, 80, 96, 112, 120, 140, 160, 180, 200, 220, 240, 248,
  260, 280, 320, 360, 400, 440, 480, 560, 640, 720, 760, 800,
] as const;

export const radius = {
  pill: "9999px",
  panel: "8px",
  menu: "10px",
  item: "4px",
  popover: "10px",
  dialog: "14px",
  sheet: "10px",
  group: "6px",
  well: "4px",
  tooltip: "8px",
  palette: "14px",
  "palette-item": "8px",
  sidebar: "8px",
  checkbox: "4px",
  org: "6px",
  kbd: "4px",
  code: "4px",
  bar: "2px",
  cell: "2px",
  avatar: "4px",
  field: "18px",
  textarea: "10px",
  "cell-lg": "8px",
  "tooltip-lg": "10px",
  frame: "16px",
  toast: "14px",
} as const;

export const shadow = {
  ring: mode("inset 0 0 0 1px var(--k-line)", "inset 0 0 0 1px var(--k-line)"),
  control: mode("inset 0 0 0 1px var(--k-line)", "inset 0 0 0 1px var(--k-line)"),
  "control-hover": mode("inset 0 0 0 1px var(--k-line-strong)", "inset 0 0 0 1px var(--k-line-strong)"),
  "control-on-fill": mode("inset 0 0 0 1px var(--k-line-strong)", "inset 0 0 0 1px var(--k-line-strong)"),
  "control-on-picture": mode(
    "inset 0 0 0 1px var(--k-line-strong), 0 1px 3px rgb(0 0 0 / 0.2)",
    "inset 0 0 0 1px var(--k-line-strong), 0 1px 3px rgb(0 0 0 / 0.5)",
  ),
  "control-selected": mode("inset 0 0 0 2px var(--k-ink)", "inset 0 0 0 2px var(--k-ink)"),
  field: mode("inset 0 0 0 1px var(--k-line-field)", "inset 0 0 0 1px var(--k-line-field)"),
  "field-hover": mode("inset 0 0 0 1px var(--k-line-field-hover)", "inset 0 0 0 1px var(--k-line-field-hover)"),
  selector: mode("inset 0 0 0 1px var(--k-line-field)", "inset 0 0 0 1px var(--k-line-field)"),
  composer: mode("inset 0 0 0 1px var(--k-line-field)", "inset 0 0 0 1px var(--k-line-field)"),
  "composer-hover": mode("inset 0 0 0 1px var(--k-line-field-hover)", "inset 0 0 0 1px var(--k-line-field-hover)"),
  "selector-hover": mode("inset 0 0 0 1px var(--k-line-field-hover)", "inset 0 0 0 1px var(--k-line-field-hover)"),
  frame: mode("0 0 0 1px var(--k-line)", "0 0 0 1px var(--k-line)"),
  xs: mode("0 0 0 1px var(--k-line)", "0 0 0 1px var(--k-line)"),
  raised: mode("0 0 0 1px var(--k-line), 0 1px 2px rgb(0 0 0 / 0.04), 0 12px 32px -12px rgb(0 0 0 / 0.16)", "0 0 0 1px #262626, 0 16px 40px rgb(0 0 0 / 0.8)"),
  dialog: mode("0 0 0 1px var(--k-line), 0 1px 2px rgb(0 0 0 / 0.04), 0 24px 48px -24px rgb(0 0 0 / 0.22)", "0 0 0 1px #2a2a2a, 0 32px 80px rgb(0 0 0 / 0.9)"),
  panel: mode("0 0 0 1px var(--k-panel-ring)", "0 0 0 1px var(--k-panel-ring)"),
  segment: mode("inset 0 0 0 1px var(--k-line-strong)", "inset 0 0 0 1px var(--k-line-strong)"),
  toast: mode("inset 0 0 0 1px var(--k-toast-ring), 0 16px 40px -16px rgb(0 0 0 / 0.35)", "inset 0 0 0 1px var(--k-toast-ring), 0 16px 40px rgb(0 0 0 / 0.8)"),
} as const;

export const themeDisplay = {
  "show-light": mode("block", "none"),
  "show-dark": mode("none", "block"),
} as const;

export const material = {
  "primary-gradient": mode("none", "none"),
  "primary-shadow": mode("none", "none"),
  "danger-gradient": mode("none", "none"),
  "danger-shadow": mode("none", "none"),
} as const;

export const motion = {
  duration: {
    fast: 120,
    press: 120,
    swap: 200,
    "close-overlay": 120,
    overlay: 180,
    "close-dialog": 150,
    dialog: 200,
    "close-sheet": 200,
    sheet: 260,
    "toast-in": 220,
    "toast-out": 160,
    indicator: 180,
    disclosure: 160,
    chart: 240,
    roll: 280,
    check: 140,
    radio: 160,
    copied: 1200,
    fresh: 1000,
  },
  ease: {
    standard: "cubic-bezier(0.23, 1, 0.32, 1)",
    overlay: "cubic-bezier(0.16, 1, 0.3, 1)",
    exit: "cubic-bezier(0.23, 1, 0.32, 1)",
    move: "cubic-bezier(0.77, 0, 0.175, 1)",
    drawer: "cubic-bezier(0.32, 0.72, 0, 1)",
    pulse: "cubic-bezier(0.4, 0, 0.6, 1)",
  },
  skeleton: { duration: 1600, low: 0.55 },
  spinner: { turn: 1800, delay: 300, minimum: 400 },
} as const;

export const z = { sticky: 10, sheet: 40, overlay: 50, toast: 60, tooltip: 70 } as const;

export const optical = {
  "leading-icon": 2,
  "trailing-chevron": 2,
} as const;

export const width = {
  prose: "68ch",
  // A summary under a title: about 70 characters of Inter a line, where 68ch ran to 90.
  summary: "52ch",
  settings: 760,
  auth: 400,
  menuMin: 220,
  menuMax: 360,
  tooltipMax: 280,
  palette: 640,
  fieldLabel: 240,
  aside: 320,
  banner: 480,
  kv: 480,
  settingsRow: 480,
  chartLegend: 480,
  cellSm: 208,
  cellMd: 320,
  cellLg: 512,
} as const;

/**
 * Where a dashboard spreads out, by its own width, not the window's: beside an open sidebar or in a narrow app window it
 * stays in one column until each of its columns keeps a cell's title and note whole on one line in German, the longest of
 * the console's languages. Its totals stand in one row from 192px a tab, and two to a row below that.
 */
export const dashboard = {
  columns: { 2: 768, 3: 960, 4: 1024, 5: 1280, 6: 1536, 12: 960 },
  tabs: { 3: 576, 4: 768, 5: 960, 6: 1152 },
} as const;

export const breakpoint = { sidebar: 1024 } as const;
