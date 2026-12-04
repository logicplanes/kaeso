import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const assets = join(root, "crates/kaeso-mail/assets");
const { drawReleaseArt, serializeArt, RELEASE_ART_VIEW } = await import(join(root, "packages/ui/src/components/release-art/drawing.ts"));
const { art } = await import(join(root, "packages/tokens/src/tokens.ts"));

export const COVERS = [
  { name: "release", art: { version: 1, seed: 2611, style: "glow", palette: 1 } },
  { name: "welcome", art: { version: 1, seed: 1407, style: "glow", palette: 0 } },
  { name: "summary", art: { version: 1, seed: 3301, style: "glow", palette: 3 } },
  { name: "costs", art: { version: 1, seed: 905, style: "glow", palette: 2 } },
  { name: "apps", art: { version: 1, seed: 7212, style: "glow", palette: 4 } },
];

export const BANDS = [
  { name: "request", art: { version: 1, seed: 4410, style: "glow", palette: 10 } },
  { name: "security", art: { version: 1, seed: 1893, style: "glow", palette: 9 } },
  { name: "org", art: { version: 1, seed: 6027, style: "glow", palette: 6 } },
  { name: "alert", art: { version: 1, seed: 3158, style: "glow", palette: 7 } },
  { name: "notice", art: { version: 1, seed: 7741, style: "glow", palette: 8 } },
];
const BAND = { height: 144, left: 60, width: 132 };

const MARK = { width: 232 };

function wordmark(place, bandTop = 0) {
  const svg = readFileSync(join(assets, "wordmark-light.svg"), "utf8");
  const [, x, y, w, h] = /viewBox="([\d.]+) ([\d.]+) ([\d.]+) ([\d.]+)"/.exec(svg).map(Number);
  const fill = svg.slice(svg.lastIndexOf("<g "));
  const paths = [...fill.matchAll(/<path d="([^"]+)"\/>/g)].map((m) => `<path d="${m[1]}"/>`).join("");
  const view = RELEASE_ART_VIEW.wide;
  const width = place === "band" ? BAND.width : MARK.width;
  const scale = width / w;
  const left = place === "band" ? BAND.left : (view.w - width) / 2;
  const top = place === "band" ? bandTop + (BAND.height - h * scale) / 2 : (view.h - h * scale) / 2;
  return `<g fill="#ffffff" transform="translate(${left.toFixed(2)} ${top.toFixed(2)}) scale(${scale.toFixed(6)}) translate(${-x} ${-y})">${paths}</g>`;
}

function light(spec) {
  const svg = serializeArt(drawReleaseArt(spec, { shape: "wide", idPrefix: "cover" }));
  // The art's grain is noise that would add a third to each JPEG, so a cover carries the light without it.
  return svg.replace(/<filter[^]*?<\/filter>/, "").replace(/ filter="url\(#[^"]+\)"/, "");
}

export function cover(spec) {
  return `${light(spec).replace(/<\/svg>$/, `${wordmark("cover")}</svg>`)}\n`;
}

// A band keeps the edge its light rises from, and takes the first seed whose light stands clear of the wordmark.
export function band(spec) {
  const view = RELEASE_ART_VIEW.wide;
  for (let seed = spec.seed; ; seed++) {
    const svg = light({ ...spec, seed });
    const [, cx, cy] = /id="cover-bloom"[^>]* cx="([-\d.]+)" cy="([-\d.]+)"/.exec(svg).map(Number);
    if (cx < view.w * 0.6 || cx > view.w * 0.85) continue;
    const top = cy < view.h / 2 ? 0 : view.h - BAND.height;
    const strip = svg.replace(/viewBox="[^"]+"/, `viewBox="0 ${top} ${view.w} ${BAND.height}"`);
    return `${strip.replace(/<\/svg>$/, `${wordmark("band", top)}</svg>`)}\n`;
  }
}

// The gateway draws a release's own cover from its stored artwork (crates/kaeso-mail/src/glow.rs). It reads the
// lights from glows.json, and its drawing must give these covers byte for byte.
export const SAMPLE_SEEDS = [1, 905, 2611, 65535, 1407972296, 2516674756, 3335140266, 4294967295];

export const glows = () => `${JSON.stringify(art.glows.map((g) => g.stops))}\n`;

export function samples() {
  const sha256 = (text) => createHash("sha256").update(text).digest("hex");
  const all = [];
  for (let palette = 0; palette < art.glows.length; palette++)
    for (const seed of SAMPLE_SEEDS) all.push({ seed, palette, sha256: sha256(cover({ version: 1, seed, style: "glow", palette })) });
  return `${JSON.stringify(all, null, 1)}\n`;
}

export const glowsFile = join(assets, "glows.json");
export const samplesFile = join(assets, "release-covers.json");
export const file = (name) => join(assets, `cover-${name}.svg`);
export const bandFile = (name) => join(assets, `band-${name}.svg`);

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  for (const c of COVERS) writeFileSync(file(c.name), cover(c.art));
  for (const b of BANDS) writeFileSync(bandFile(b.name), band(b.art));
  writeFileSync(glowsFile, glows());
  writeFileSync(samplesFile, samples());
}
