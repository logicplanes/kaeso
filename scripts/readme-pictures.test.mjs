import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const read = (file) => readFileSync(new URL("../" + file, import.meta.url), "utf8");

const pictures = [...read("README.md").matchAll(/<picture>.*?<\/picture>/gs)].map(([picture]) =>
  [...picture.matchAll(/(?:src|srcset)="https:\/\/raw\.githubusercontent\.com\/logicplanes\/kaeso\/dev\/([^"]+)"/g)].map((match) => match[1]),
);
const drawings = pictures.filter(([dark]) => dark.endsWith(".svg"));

const turnsDark = /<style>@media \(prefers-color-scheme:dark\)\{(.+)\}<\/style>/;
// Before https://bugs.webkit.org/show_bug.cgi?id=283489, Safari answers "light" inside every SVG image, so the dark
// drawing would turn black on dark pages there. Only Safari knows this font.
const turnsLight = /<style>@supports not \(font:-apple-system-body\)\{@media \(prefers-color-scheme:light\)\{(.+)\}\}<\/style>/;

function repainted(svg, style) {
  const [, rules] = svg.match(style) ?? assert.fail(`no style that matches ${style}`);
  const paint = new Map([...rules.matchAll(/\[([a-z-]+="[^"]+")\]\{([a-z-]+):([^}]+)\}/g)].map(([, from, name, value]) => [from, `${name}="${value}"`]));
  return plain(svg).replace(/\b[a-z-]+="[^"]+"/g, (attribute) => paint.get(attribute) ?? attribute);
}

const plain = (svg) => svg.replace(/\n *<style>.*<\/style>/, "");

test("every README drawing takes the other theme's colors on a page of the other theme", () => {
  assert.ok(drawings.length > 0);
  for (const [darkFile, lightFile] of drawings) {
    assert.equal(darkFile, lightFile.replace("-light.svg", "-dark.svg"));
    const [dark, light] = [read(darkFile), read(lightFile)];
    assert.equal(repainted(light, turnsDark), plain(dark), lightFile);
    assert.equal(repainted(dark, turnsLight), plain(light), darkFile);
  }
});
