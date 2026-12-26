import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import {
  builds,
  IDENTIFIES,
  DRAWINGS,
  LOGO_HOSTS,
  PERMITTED,
  PLAIN,
  SCAN_SKIPS,
  add,
  checkBuilt,
  checkFiles,
  checkWritten,
  entryOf,
  loadRegistry,
  noticeTable,
  pathStrings,
  root,
  scan,
  sha256,
  sizeOf,
  tables,
  takeOut,
  underTable,
  unsafe,
  validate,
} from "./brand-assets.mjs";

const registry = loadRegistry();
const notice = readFileSync(join(root, "NOTICE.md"), "utf8");
const LONG_PATH = "M1 2h3v4c1.5 2.5 3.5 4.5 5.5 6.5l-7 8.25h9.5z";
const SVG = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="${LONG_PATH}"/></svg>`;

const mark = (more = {}) => ({
  id: "example",
  owner: "Example",
  rightsHolder: "Example, Inc.",
  product: "Example API",
  shownFor: { provider: ["example"] },
  files: {
    light: {
      file: "brands/example/light.svg",
      sha256: sha256(SVG),
      size: [70, 70],
      from: { url: "https://example.com/logo.svg", page: "https://example.com/brand", retrieved: "2026-12-26", sha256: sha256(SVG) },
    },
  },
  fit: "mark",
  basis: IDENTIFIES,
  conditions: [],
  ...more,
});
const named = (more = {}) => ({
  id: "quiet",
  owner: "Quiet",
  product: "Quiet API",
  shownFor: { provider: ["quiet"] },
  fingerprints: [sha256(LONG_PATH)],
  ...more,
});
const book = (more = {}) => ({ version: 2, reviewed: "2026-12-26", marks: [mark()], named: [], retired: [], assets: [], ...more });
const problems = (...marks) => validate(book({ marks })).join("\n");

test("the repository's registry is valid, its files are the ones on record and what follows from it is written", () => {
  assert.deepEqual(validate(registry), []);
  assert.deepEqual(checkFiles(registry), []);
  assert.deepEqual(checkWritten(registry), []);
});

test("no tracked file draws a mark Kaeso doesn't show or loads a logo from another site", () => {
  const files = execFileSync("git", ["ls-files", "-z"], { cwd: root, encoding: "utf8" })
    .split("\0")
    .filter((file) => file && !SCAN_SKIPS.has(file))
    .map((file) => join(root, file));
  assert.deepEqual(scan(registry, files), []);
});

test("a mark ships with a basis, the owner's address and both hashes", () => {
  assert.equal(problems(mark()), "");
  assert.match(problems(mark({ basis: "We like it." })), /basis must be/);
  const { light } = mark().files;
  assert.match(problems(mark({ files: { light: { ...light, sha256: "abc" } } })), /needs the sha256/);
  assert.match(problems(mark({ files: { light: { ...light, from: { ...light.from, url: "a mail" } } } })), /from\.url must be the address/);
  assert.match(problems(mark({ files: { dark: light } })), /files\.light is missing/);
});

test("a permission is claimed only with its date", () => {
  assert.match(problems(mark({ basis: PERMITTED })), /has its date in permitted/);
  assert.match(problems(mark({ permitted: "2026-12-11" })), /only such a mark/);
  assert.equal(problems(mark({ basis: PERMITTED, permitted: "2026-12-11" })), "");
});

test("an owner named in words has no mark, whatever else is right about it", () => {
  const entry = named({ owner: "EXAMPLE", shownFor: { source: ["example"] } });
  assert.match(validate(book({ named: [entry] })).join("\n"), /Kaeso names Example in words, so it shows none of its marks/);
  assert.match(validate(book({ named: [named({ why: "a reason" })] })).join("\n"), /every one reads the same/);
});

test("a redrawn mark says whose drawing it is", () => {
  const { light } = mark().files;
  const from = { ...light.from, url: "https://cdn.jsdelivr.net/npm/simple-icons@16/icons/example.svg" };
  assert.match(problems(mark({ files: { light: { ...light, from } } })), /name it in from\.redraw/);
  assert.equal(problems(mark({ files: { light: { ...light, from: { ...from, redraw: "Simple Icons 16.38.1" } } } })), "");
});

test("the registry holds nothing private", () => {
  assert.match(problems(mark({ note: "The maintainer has a subscription." })), /says something private/);
  assert.match(problems(mark({ conditions: ["Write to brand@example.com."] })), /no one's email address/);
});

test("each key has one mark, and each entry its own id", () => {
  assert.match(problems(mark(), mark({ id: "other" })), /provider example is already example's/);
  assert.match(problems(mark(), mark({ shownFor: { maker: ["example"] } })), /id is used twice/);
});

test("an SVG holds no script, no outside reference and nothing that follows the computer's theme", () => {
  assert.deepEqual(unsafe(SVG), []);
  for (const [bad, what] of [
    ["<script>1</script>", /script/],
    ['<g onload="x()"/>', /script/],
    ['<image href="https://example.com/a.png"/>', /outside reference/],
    ["<style>@import 'a.css'</style>", /outside reference/],
    ["<style>@media (prefers-color-scheme: dark){}</style>", /follows the computer/],
    ["<text>Example</text>", /live text/],
    ['<s:script xmlns:s="http://www.w3.org/2000/svg">1</s:script>', /s:script/],
    ["<foreignObject/>", /foreignObject/],
    ["<!-- <script> -->", /a comment/],
    ["<!-<!---->-<script>1</script>", /a comment/],
    [`<g id=' xmlns="'/><script>1</script><g id='"'/>`, /script>, which no drawing needs/],
    ["<SCRIPT>1</SCRIPT>", /SCRIPT>, which no drawing needs/],
    ['<é:script xmlns:é="http://www.w3.org/2000/svg">1</é:script>', /é:script/],
    ['<g xmlns:a="https://example.com/a"/>', /outside reference/],
    ['<g fill="a"onload="x()"/>', /a script/],
    ['<g/onload="x()"/>', /a script/],
    ['<image href="data:image/svg+xml;base64,PHN2Zz4="/>', /outside reference/],
    ['<rect style="fill:u&#114;l(a.svg)"/>', /an escaped character/],
    ["<style>rect{fill:\\75rl(a.svg)}</style>", /an escaped character/],
    ['<g id="&#0114;"/>', /an escaped character/],
    ['<g id="&#x72;"/>', /an escaped character/],
    ['<rect fill="u"><animate values="https://example.com"/></rect>', /animate/],
    ["<style>rect{fill:light-dark(red,blue)}</style>", /follows the computer/],
    ['<style>rect{mask:image-set("a.png" 1x)}</style>', /outside reference/],
  ])
    assert.match(unsafe(SVG.replace("</svg>", `${bad}</svg>`)).join(), what);
  assert.deepEqual(unsafe(SVG.replace("</svg>", '<use href="#a"/><g fill="url(#b)"/></svg>')), []);
  assert.deepEqual(unsafe(SVG.replace("</svg>", '<image href="data:image/png;base64,ab//cd=="/></svg>')), []);
  assert.deepEqual(unsafe(SVG.replace("</svg>", '<g id="&#231;&#30334;"/></svg>')), []);
  assert.match(unsafe(`<!DOCTYPE svg [<!ENTITY a "b">]>${SVG}`).join(), /entity/);
  assert.match(unsafe("<svg/>").join(), /neither a viewBox nor a width and height/);
  assert.deepEqual(unsafe(`<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><path d="${LONG_PATH}"/></svg>`), []);
});

test("a changed, missing or unlisted file fails", () => {
  const base = mkdtempSync(join(tmpdir(), "brands-"));
  const folder = join(base, "packages/ui/brands/example");
  mkdirSync(folder, { recursive: true });
  assert.match(checkFiles(book(), base).join(), /light\.svg is missing/);
  writeFileSync(join(folder, "light.svg"), SVG);
  assert.deepEqual(checkFiles(book(), base), []);
  writeFileSync(join(folder, "dark.svg"), SVG);
  assert.match(checkFiles(book(), base).join(), /dark\.svg: no entry/);
  writeFileSync(join(folder, "light.svg"), SVG.replace("24 24", "25 25"));
  assert.match(checkFiles(book(), base).join(), /isn't the file on record/);
});

test("finds a mark Kaeso doesn't show in code, in a picture and inside a data address, and logos loaded from logo services", () => {
  const files = {
    "/a.ts": `export const X = { d: "${LONG_PATH}" };`,
    "/b.svg": SVG,
    "/c.js": `const e="data:image/svg+xml;base64,${Buffer.from(SVG).toString("base64")}";`,
    "/d.js": `const e="data:image/svg+xml,${encodeURIComponent(SVG)}";`,
    "/g.js": `const e="data:image/svg+xml,${SVG.replaceAll('"', "'").replaceAll("<", "%3c").replaceAll(">", "%3e").replaceAll(" ", "%20")}";`,
    "/h.js.map": JSON.stringify({ sourcesContent: [SVG] }),
    "/e.tsx": `<img src="https://${LOGO_HOSTS[0]}/example.com" />`,
    "/f.ts": `export const Y = "${LONG_PATH.replace("9.5", "9.4")}";`,
  };
  const found = scan(book({ named: [named()] }), Object.keys(files), (file) => files[file]);
  assert.equal(found.filter((p) => p.includes("draws quiet")).length, 6);
  assert.equal(found.filter((p) => p.includes(LOGO_HOSTS[0])).length, 1);
  assert.equal(found.length, 7);
});

test("a build carries no picture of a mark that isn't on record", () => {
  const read = (file) => (file.includes("example") ? SVG : "other");
  assert.deepEqual(checkBuilt(book(), ["/dist/brands/example.12345678.svg", "/dist/fonts/a.woff2"], read), []);
  assert.match(checkBuilt(book(), ["/dist/brands/stranger.svg"], read).join(), /no entry/);
  assert.match(checkBuilt(book(), ["/dist/assets/stranger-dark.12345678-Bx1IXYjj.svg"], read).join(), /no entry/);
});

const DRAWN = `export const PROVIDER_MARKS = {
  other: {
    d: "M9 9h1v1H9z",
  },
  example: {
    viewBox: "0 0 9 9",
    parts: [{ d: "M1 1h2v3H1z", color: "a" }, { d: "M4 4h2v3H4z", color: "b" }],
  },
};
`;
const readMark = (file) => Buffer.from(file.endsWith(".ts") ? DRAWN : SVG);

test("taking out one mark takes out all of its owner's, its older drawings too, and remembers what they looked like", () => {
  const second = mark({ id: "example-app", shownFor: { client: ["example"] } });
  const { registry: after, drawings } = takeOut(
    book({ marks: [mark(), second, mark({ id: "other", owner: "Other", shownFor: { provider: ["other"] } })] }),
    "Example, Inc.",
    readMark,
  );
  assert.deepEqual(
    after.marks.map(({ id }) => id),
    ["other"],
  );
  assert.deepEqual(
    after.named.map(({ id }) => id),
    ["example", "example-app"],
  );
  assert.deepEqual(after.named[0].fingerprints, [sha256(SVG), sha256(LONG_PATH), sha256("M1 1h2v3H1z"), sha256("M4 4h2v3H4z")]);
  const [text] = Object.values(drawings);
  assert.equal(text, DRAWN.replace("M1 1h2v3H1z", PLAIN).replace("M4 4h2v3H4z", PLAIN));
  assert.equal(scan(after, ["/a.svg"], () => SVG).length, 1);
  assert.equal(scan(after, ["/a.ts"], () => DRAWN).length, 1);
  assert.deepEqual(
    scan(after, ["/a.ts"], () => text),
    [],
  );
  assert.match(validate({ ...after, marks: [mark()], named: after.named.slice(1) }).join(), /so it shows none of its marks/);
  assert.throws(() => takeOut(book(), "nobody"), /shows no mark called nobody/);
});

test("every owner can be taken out: what is left is valid and draws none of its marks", () => {
  const files = [...new Set(registry.marks.flatMap((entry) => Object.values(entry.files).map(({ file }) => `packages/ui/${file}`)))].concat(
    Object.values(DRAWINGS),
  );
  const text = Object.fromEntries(files.map((file) => [file, readFileSync(join(root, file))]));
  for (const owner of new Set(registry.marks.map((entry) => entry.owner))) {
    const { registry: after, taken, drawings } = takeOut(registry, owner, (file) => text[file]);
    assert.deepEqual(validate(after), [], owner);
    const gone = new Set(taken.flatMap((entry) => Object.values(entry.files).map(({ file }) => `packages/ui/${file}`)));
    const left = files.filter((file) => !gone.has(file)).map((file) => join(root, file));
    assert.deepEqual(
      scan(after, left, (path) => drawings[path.slice(root.length + 1)] ?? text[path.slice(root.length + 1)]),
      [],
      owner,
    );
  }
});

test("a mark's folder is taken over only when it is one, and an owner in words only on purpose", () => {
  const base = mkdtempSync(join(tmpdir(), "marks-"));
  const folder = join(base, "example");
  mkdirSync(folder);
  writeFileSync(join(folder, "light.svg"), SVG);
  const drawn = { ratio: 1, ink: 0.6, width: 1, height: 1 };
  const from = { url: "https://example.com/logo.svg", retrieved: "2026-12-26", sha256: sha256(SVG), shipped: sha256(SVG), drawn };
  const source = {
    owner: "Example Inc.",
    rightsHolder: "Example, Inc.",
    product: "Example API",
    files: { light: from },
    fit: "mark",
    shownFor: { provider: ["example"] },
  };
  writeFileSync(join(folder, "source.json"), JSON.stringify(source));
  assert.deepEqual(validate(add(book({ marks: [] }), folder)), []);
  const words = book({
    marks: [],
    named: [named({ owner: "Example", shownFor: { provider: ["example"] } }), named({ id: "app", owner: "Example", shownFor: { client: ["app"] } })],
  });
  assert.throws(() => add(words, folder), /--bring-back takes its mark over/);
  const back = add(words, folder, true);
  assert.deepEqual(
    back.named.map(({ id }) => id),
    ["app"],
  );
  assert.match(validate(back).join(), /Kaeso names Example Inc\. in words/);
  assert.throws(() => add(book(), join(base, "Not a mark")), /lowercase words/);
  assert.throws(() => add(book(), join(root, "packages/ui/brands/cartesia")), /is what ships/);
});

test("marks of every shape weigh the same: equal area, a thin one larger, a solid one smaller, none at the edge", () => {
  const drawn = (ratio, ink, more = {}) => ({ ratio, ink, width: 1, height: 1, ...more });
  const area = ([w, h]) => w * h;
  assert.deepEqual(sizeOf(drawn(1, 0.6)), [68, 68]);
  assert.ok(Math.abs(area(sizeOf(drawn(1.3, 0.6))) - 68 * 68) < 20);
  assert.ok(sizeOf(drawn(1, 0.2))[0] > 68);
  assert.ok(sizeOf(drawn(1, 1))[0] < 68);
  assert.equal(sizeOf(drawn(6, 0.6))[0], 80);
  assert.deepEqual(sizeOf(drawn(1, 0.6, { width: 0.5, height: 0.5 })), [136, 136]);
  assert.deepEqual(sizeOf(drawn(1, 0.6), { height: 30 }), [75, 75]);
  assert.deepEqual(sizeOf(drawn(1, 0.6), { height: 64 }), [68, 68]);
});

test("a drawing off its canvas's middle moves back to it", () => {
  assert.deepEqual(sizeOf({ ratio: 1, ink: 0.6, width: 0.8, height: 0.8, x: -0.1, y: 0 }), [85, 85, 8.5, 0]);
  assert.equal(sizeOf({ ratio: 1, ink: 0.6, width: 1, height: 1, x: 0.01, y: 0.01 }).length, 2);
});

test("a minimum size is the drawing's: empty canvas around it doesn't count", () => {
  const drawn = { width: 0.94, height: 0.625, ratio: 1.5, ink: 0.45 };
  const source = { files: { light: { name: "light.svg", drawn } }, fit: "mark", minimum: 12, shownFor: { maker: ["example"] } };
  assert.match(Object.values(tables(book({ marks: [entryOf("example", source)] })))[0], /from: 28/);
});

test("a mark keeps its owner's minimum size: smaller tiles are left out of its table row", () => {
  const row = (minimum) => /from: (\d+)/.exec(Object.values(tables(book({ marks: [mark({ minimum })] })))[0])?.[1];
  assert.equal(row(undefined), undefined);
  assert.equal(row({ width: 10 }), undefined);
  assert.equal(row({ height: 16 }), "28");
  assert.equal(row({ height: 64 }), "0");
});

test("below the owner's minimum size a tile shows the owner's site icon, where the entry has one", () => {
  const { light } = mark().files;
  const small = { ...light, file: "brands/example/small.png", size: [60, 60] };
  const entry = mark({ minimum: { height: 28 }, files: { light, small } });
  assert.equal(problems(entry), "");
  assert.match(
    Object.values(tables(book({ marks: [entry] })))[0],
    /from: 40, small: \{ image: new URL\("[./]+brands\/example\/small\.png", import\.meta\.url\)\.href, size: \[60, 60\] \}/,
  );
  assert.match(problems({ ...entry, minimum: undefined }), /files\.small is for a mark whose owner asks for a minimum size/);
});

test("an app icon with corners of its own names its background color, which the tile takes", () => {
  const { size, ...light } = mark().files.light;
  const dark = { ...light, file: "brands/example/dark.svg", behind: "#fcfaf6" };
  const entry = mark({ fit: "tile", files: { light: { ...light, behind: "#ff6900" }, dark } });
  assert.equal(problems(entry), "");
  assert.match(Object.values(tables(book({ marks: [entry] })))[0], /fill: true, behind: "#ff6900", darkBehind: "#fcfaf6"/);
  assert.match(problems(mark({ fit: "tile", files: { light: { ...light, behind: "orange" } } })), /files\.light\.behind is the background color/);
  assert.match(problems(mark({ files: { light: { ...light, size, behind: "#ff6900" } } })), /files\.light\.behind is the background color/);
  const source = { files: { light: { name: "light.svg", behind: "#ff6900" } }, fit: "tile", shownFor: { provider: ["example"] } };
  assert.equal(entryOf("example", source).files.light.behind, "#ff6900");
});

test("a mark whose owner forbids changes quotes the owner and gets no color behind it, and an icon with its own background stands alone", () => {
  const { size, ...light } = mark().files.light;
  const conditions = ["Do not modify our logo in any way."];
  const asIs = (over) => mark({ asIs: true, conditions, ...over });
  assert.equal(problems(asIs()), "");
  assert.match(problems(asIs({ conditions: [] })), /asIs needs the owner's sentence in conditions/);
  assert.match(problems(asIs({ asIs: "yes" })), /asIs is true or left out/);
  assert.match(problems(asIs({ fit: "tile", files: { light } })), /stands alone: a tile would cut its corners/);
  const icon = (over, file = {}) => asIs({ fit: "tile", alone: true, files: { light: { ...light, ...file } }, ...over });
  assert.equal(problems(icon()), "");
  assert.match(problems(icon({}, { behind: "#ff6900" })), /no color of Kaeso's goes behind it/);
  assert.match(problems(icon({ ground: "light" })), /on no ground of Kaeso's/);
  assert.match(problems(icon({ asIs: undefined })), /one its owner forbids changes to/);
  assert.match(problems(icon({ alone: "yes" })), /alone is true or left out/);
  const row = (entry) => Object.values(tables(book({ marks: [entry] })))[0];
  assert.match(row(icon()), /fill: true, alone: true/);
  assert.match(row(asIs({ alone: true })), /size: \[\d+, \d+\], alone: true/);
  assert.doesNotMatch(row(asIs()), /alone|example: \{[^}]*(fill|[bB]ehind)/);
});

test("a square icon that stands alone is at most 8 % smaller than a tile, and no other icon has a size", () => {
  const { size, ...light } = mark().files.light;
  const icon = (side, over) =>
    mark({ asIs: true, alone: true, conditions: ["Do not crop our logo."], fit: "tile", files: { light: { ...light, size: [side, side] } }, ...over });
  assert.equal(problems(icon(92)), "");
  assert.equal(problems(icon(95)), "");
  for (const side of [91, 100]) assert.match(problems(icon(side)), /up to 8 % smaller than a tile/);
  assert.match(problems(icon(95, { files: { light: { ...light, size: [95, 93] } } })), /up to 8 % smaller than a tile/);
  assert.match(problems(icon(95, { asIs: undefined, alone: undefined })), /has a size only where it stands alone/);
  assert.match(Object.values(tables(book({ marks: [icon(95)] })))[0], /size: \[95, 95\], alone: true/);
});

test("a folder's source.json says what stands alone and how large", () => {
  const source = { asIs: true, alone: true, conditions: ["Keep clear space."], shownFor: { provider: ["example"] } };
  const icon = entryOf("example", { ...source, fit: "tile", size: 95, files: { light: { name: "light.svg" } } });
  assert.deepEqual([icon.asIs, icon.alone, icon.files.light.size], [true, true, [95, 95]]);
});

test("a change isn't held up by the builds from before it, which the check reads as soon as nothing changes", () => {
  const base = mkdtempSync(join(tmpdir(), "builds-"));
  mkdirSync(join(base, "packages/ui/dist"), { recursive: true });
  assert.deepEqual(builds(undefined, base), ["packages/ui/dist"]);
  for (const command of ["--take-out", "--add", "--bring-back", "--write"]) assert.deepEqual(builds(command, base), []);
});

test("an owner's JPEG ships as it is", () => {
  const { light } = mark().files;
  assert.equal(problems(mark({ files: { light: { ...light, file: "brands/example/light.jpg" } } })), "");
  assert.match(problems(mark({ files: { light: { ...light, file: "brands/example/light.gif" } } })), /must be brands\/example\/light/);
});

test("a folder with a mark's files and what is known about them becomes its entry", () => {
  const drawn = { ratio: 1, ink: 0.6, width: 1, height: 1 };
  const file = { name: "light.svg", url: "https://example.com/logo.svg", retrieved: "2026-12-26", sha256: "a".repeat(64), shipped: "b".repeat(64), drawn };
  const source = {
    owner: "Example",
    rightsHolder: "Example, Inc.",
    product: "Example API",
    files: { light: file },
    fit: "mark",
    ground: null,
    minimum: null,
    terms: null,
    licence: null,
    shownFor: { provider: ["example"], maker: [], kpmr: ["x"] },
  };
  const entry = entryOf("example", source);
  assert.equal(problems(entry), "");
  assert.equal(entry.basis, IDENTIFIES);
  assert.deepEqual(entry.shownFor, { provider: ["example"] });
  assert.equal("ground" in entry, false);
  assert.equal(entryOf("example", { ...source, permitted: "2026-12-11" }).basis, PERMITTED);
});

test("NOTICE.md has one line for each owner, in alphabetical order", () => {
  const table = noticeTable(
    book({
      marks: [
        mark({ id: "z", owner: "zeta", shownFor: { source: ["z"] } }),
        mark(),
        mark({ id: "app", product: "Example app", shownFor: { client: ["example"] }, guidelines: "https://example.com/rules" }),
      ],
    }),
  );
  const [, , first, second, ...rest] = table.split("\n");
  assert.equal(
    first,
    "| Example | Example app, Example API (provider, client) | [example.com](https://example.com/brand) | [the owner's guidelines](https://example.com/rules) |",
  );
  assert.match(second, /^\| zeta /);
  assert.deepEqual(rest, []);
});

test("NOTICE.md carries each file's own licence and each line an owner asks for, once", () => {
  const line = "Example is a trademark of Example, Inc.";
  const text = underTable(
    book({
      marks: [
        mark({ attribution: line, licence: { id: "MIT", notice: "Copyright (c) Example" } }),
        mark({ id: "app", attribution: line, shownFor: { client: ["app"] } }),
      ],
    }),
  );
  assert.match(text, /- Example API: \[MIT\]\(https:\/\/spdx\.org\/licenses\/MIT\.html\), Copyright \(c\) Example/);
  assert.equal(text.split(line).length, 2);
  assert.equal(underTable(book()), "");
});

test("a notice or a table that differs from the registry fails", () => {
  const book2 = book({ marks: [mark({ licence: { id: "MIT", notice: "Copyright (c) Nobody" } })] });
  const read = (file) => (file.endsWith("NOTICE.md") ? "<!-- marks: written by scripts/brand-assets.mjs --write -->\nold\n<!-- /marks -->" : "old");
  const found = checkWritten(book2, read).join("\n");
  assert.match(found, /brands\.ts: differs/);
  assert.match(found, /NOTICE\.md: differs/);
  assert.match(found, /lacks the notice "Copyright \(c\) Nobody"/);
});

test("reads the path strings marks are written in", () => {
  assert.deepEqual(pathStrings(`d: "M0 0h1z", other: "Mistral", 'm4.7 15.9 4.7-2.6z', \`M2 2v2z\``), ["M0 0h1z", "m4.7 15.9 4.7-2.6z", "M2 2v2z"]);
});

test("NOTICE.md credits the platforms the apps, images and chart name", () => {
  for (const credit of [
    "Apple, Mac, macOS and Apple silicon are trademarks of Apple Inc.",
    "Microsoft, Azure and Windows are trademarks of the Microsoft group of companies.",
    "Linux® is the registered trademark of Linus Torvalds",
    "Docker and the Docker logo are trademarks or registered trademarks of Docker, Inc.",
    "Kubernetes, Helm and OpenTelemetry are registered trademarks of The Linux Foundation.",
  ])
    assert.ok(notice.includes(credit), `NOTICE.md lacks "${credit}"`);
});
