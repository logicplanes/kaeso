import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { wordmark } from "../packages/ui/src/components/logo/paths.ts";
import { BANDS, COVERS, band, bandFile, cover, file, glows, glowsFile, samples, samplesFile } from "./mail-covers.mjs";

test("each email cover is its release art drawn with the wordmark, as committed", () => {
  for (const c of COVERS) {
    assert.equal(readFileSync(file(c.name), "utf8"), cover(c.art), `${c.name}: run node scripts/mail-covers.mjs`);
  }
});

test("each cover is wide, carries the wordmark and draws no text", () => {
  for (const c of COVERS) {
    const svg = cover(c.art);
    assert.match(svg, /^<svg xmlns="http:\/\/www.w3.org\/2000\/svg" viewBox="0 0 840 360">/, c.name);
    assert.match(svg, /<g fill="#ffffff" transform="translate\(304\.00 /, c.name);
    assert.doesNotMatch(svg, /<text/, c.name);
    assert.deepEqual(
      [...svg.matchAll(/<path d="([^"]+)"\/>/g)].map((match) => match[1]),
      wordmark.paths,
    );
  }
});

test("each cover is a glow, as a new release's artwork is, and no two share a light", () => {
  for (const c of COVERS) assert.equal(c.art.style, "glow", c.name);
  const lights = COVERS.map((c) => c.art.palette);
  assert.equal(new Set(lights).size, lights.length);
});

test("each band is a strip of a glow with the wordmark at its left, as committed", () => {
  for (const b of BANDS) {
    const svg = band(b.art);
    assert.equal(readFileSync(bandFile(b.name), "utf8"), svg, `${b.name}: run node scripts/mail-covers.mjs`);
    assert.match(svg, /^<svg xmlns="http:\/\/www.w3.org\/2000\/svg" viewBox="0 (0|216) 840 144">/, b.name);
    assert.match(svg, /<g fill="#ffffff" transform="translate\(60\.00 /, b.name);
    assert.doesNotMatch(svg, /<text/, b.name);
  }
  const lights = [...COVERS, ...BANDS].map((c) => c.art.palette);
  assert.equal(new Set(lights).size, lights.length);
});

test("the lights and the sample covers the gateway's own drawing is held to are current", () => {
  assert.equal(readFileSync(glowsFile, "utf8"), glows(), "run node scripts/mail-covers.mjs");
  assert.equal(readFileSync(samplesFile, "utf8"), samples(), "run node scripts/mail-covers.mjs");
  assert.equal(JSON.parse(samples()).length, 12 * 8);
});
