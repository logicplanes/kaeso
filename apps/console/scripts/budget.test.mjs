import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { gzipSync } from "node:zlib";
import { afterEach, describe, expect, it } from "vitest";
import { checkBudgets, standIn, steadyNames } from "./budget.mjs";

let made = [];
afterEach(() => {
  for (const dir of made) rmSync(dir, { recursive: true, force: true });
  made = [];
});

const FILLER = "x".repeat(200);

function build({ routes = ["src/routes/page.tsx"], manifest, maps = {}, contents = {} }) {
  const root = mkdtempSync(join(tmpdir(), "kaeso-budget-"));
  made.push(root);
  for (const route of routes) {
    mkdirSync(join(root, route, ".."), { recursive: true });
    writeFileSync(join(root, route), "");
  }
  const dist = join(root, "dist");
  mkdirSync(join(dist, ".vite"), { recursive: true });
  mkdirSync(join(dist, "assets"), { recursive: true });
  writeFileSync(join(dist, ".vite/manifest.json"), JSON.stringify(manifest));
  for (const { file } of Object.values(manifest)) writeFileSync(join(dist, file), contents[file] ?? FILLER);
  for (const [file, sources] of Object.entries(maps)) writeFileSync(join(dist, `${file}.map`), JSON.stringify({ sources }));
  return { root, dist };
}

const manifest = {
  "index.html": { file: "assets/index-BkR2x9aQ.js", name: "index", isEntry: true, imports: [] },
  "src/routes/page.tsx?tsr-split=component": { file: "assets/page-DmN3kq0.js", name: "page", imports: ["_Cw7pL2z.js"] },
  "_Cw7pL2z.js": { file: "assets/Cw7pL2z.js", name: "gates" },
};
const budget = { name: "page", route: "src/routes/page.tsx", also: ["src/auth/gates.ts"], target: 1, ceiling: 2 };
const gatesMap = { "assets/Cw7pL2z.js": ["../../src/auth/gates.ts"] };

// A first load in the shape Rolldown writes it: the entry lists the chunks a route preloads, and chunks import each other
// by file name. `hashes` gives each file's content hash, which changes with any change to a chunk it names.
function release(hashes, { lazy = "a lazy page", grow = "" } = {}) {
  const [entry, page, gates, lazyPage, css] = hashes;
  const files = {
    entry: `assets/index-${entry}.js`,
    page: `assets/page-${page}.js`,
    gates: `assets/${gates}.js`,
    lazy: `assets/settings-${lazyPage}.js`,
    css: `assets/index-${css}.css`,
  };
  return {
    manifest: {
      "index.html": { file: files.entry, name: "index", isEntry: true, css: [files.css], dynamicImports: ["src/routes/page.tsx?tsr-split=component"] },
      "src/routes/page.tsx?tsr-split=component": { file: files.page, name: "page", imports: [`_${gates}.js`] },
      [`_${gates}.js`]: { file: files.gates, name: "gates" },
      "src/routes/settings.tsx?tsr-split=component": { file: files.lazy, name: "settings", imports: [`_${gates}.js`] },
    },
    maps: { [files.gates]: ["../../src/auth/gates.ts"] },
    contents: {
      [files.entry]: `const __vite__mapDeps=(i,m=__vite__mapDeps,d=(m.f||(m.f=["${files.page}","${files.gates}","${files.lazy}","${files.css}"])))=>i.map(i=>d[i]);\n${FILLER}\n//# sourceMappingURL=index-${entry}.js.map`,
      [files.page]: `import{t as e}from"./${gates}.js";${FILLER}${grow}\n//# sourceMappingURL=page-${page}.js.map`,
      [files.gates]: `export const t=1;${FILLER}\n//# sourceMappingURL=${gates}.js.map`,
      [files.lazy]: `import{t as e}from"./${gates}.js";${lazy}\n//# sourceMappingURL=settings-${lazyPage}.js.map`,
    },
  };
}

const left = (line) => Number(/ok, (\d+) B left|EXCEEDED by (\d+) B/.exec(line)?.slice(1).find(Boolean)) * (line.includes("EXCEEDED") ? -1 : 1);

describe("the bundle budgets", () => {
  it("measure a route with the chunk its extra source lives in", () => {
    const { root, dist } = build({ manifest, maps: gatesMap });
    expect(checkBudgets({ root, dist, budgets: [budget] })).toEqual({
      notes: [expect.stringMatching(/^budget: page: 0\.1 kB gzipped JS; ceiling 2 kB ok, \d+ B left; within the target$/)],
      problems: [],
    });
  });

  it("fail when a budgeted route was renamed or deleted", () => {
    const { root, dist } = build({ routes: [], manifest });
    expect(checkBudgets({ root, dist, budgets: [budget] }).problems).toEqual([
      "budget: page: src/routes/page.tsx doesn't exist; point the budget at the route's file",
    ]);
  });

  it("fail when a budgeted route or its extra source isn't in the build", () => {
    const { root, dist } = build({ manifest: { "index.html": manifest["index.html"] } });
    expect(checkBudgets({ root, dist, budgets: [budget] }).problems).toEqual(["budget: page: src/routes/page.tsx isn't in the build"]);
    const built = build({ manifest });
    expect(checkBudgets({ ...built, budgets: [budget] }).problems).toEqual(["budget: page: src/auth/gates.ts isn't in the build"]);
  });

  it("fail when a route goes over its ceiling or the entry holds page code", () => {
    const { root, dist } = build({ manifest, maps: { "assets/index-BkR2x9aQ.js": ["../../src/features/home.tsx"], ...gatesMap } });
    expect(checkBudgets({ root, dist, budgets: [{ ...budget, target: 0.01, ceiling: 0.01 }] }).problems).toEqual([
      "budget: the entry, which every page loads first, holds page code: ../../src/features/home.tsx",
      expect.stringMatching(/^budget: page: 0\.1 kB gzipped JS; ceiling 0\.01 kB EXCEEDED by \d+ B; target 0\.01 kB not met$/),
    ]);
  });

  it("measure the same bytes when a change elsewhere renames every chunk", () => {
    const before = release(["BkR2x9aQ", "DmN3kq0", "Cw7pL2z", "D0f9Tq1", "Bx4hY7pE"]);
    const after = release(["DAAAAAAA", "BBBBBBB", "CCCCCCC", "DDDDDDD", "BAAAAAAA"], { lazy: "the lazy page changed, which renamed everything" });
    const gzipped = ({ manifest, contents }) =>
      Object.values(manifest)
        .filter((chunk) => !chunk.file.includes("settings"))
        .reduce((sum, chunk) => sum + gzipSync(contents[chunk.file]).length, 0);
    expect(gzipped(after)).not.toBe(gzipped(before));
    const measured = (r) => checkBudgets({ ...build(r), budgets: [budget] });
    expect(measured(after)).toEqual(measured(before));
  });

  it("count the names of the pages' files for every page but the sign-in", () => {
    const { root, dist } = build({ manifest, maps: gatesMap });
    const [without] = checkBudgets({ root, dist, budgets: [budget] }).notes;
    const names = `globalThis.kaesoFiles="${createHash("sha512").update("names").digest("base64url")}"`;
    writeFileSync(join(dist, "assets/page-files-AbCd1234.js"), names);
    const [counted] = checkBudgets({ root, dist, budgets: [budget] }).notes;
    expect(left(without) - left(counted)).toBe(gzipSync(names).length);

    const signIn = build({
      routes: ["src/routes/sign-in.tsx"],
      manifest: { ...manifest, "src/routes/sign-in.tsx?tsr-split=component": { file: "assets/page-DmN3kq0.js", name: "page" } },
      maps: gatesMap,
    });
    const own = { name: "sign-in", route: "src/routes/sign-in.tsx", target: 1, ceiling: 2 };
    const [before] = checkBudgets({ ...signIn, budgets: [own] }).notes;
    writeFileSync(join(signIn.dist, "assets/page-files-AbCd1234.js"), names);
    expect(checkBudgets({ ...signIn, budgets: [own] }).notes).toEqual([before]);
  });

  it("count every byte a route's own files grow by", () => {
    const hashes = ["BkR2x9aQ", "DmN3kq0", "Cw7pL2z", "D0f9Tq1", "Bx4hY7pE"];
    const [before] = checkBudgets({ ...build(release(hashes)), budgets: [budget] }).notes;
    const grow = ["one", "two"]
      .map((s) => createHash("sha512").update(s).digest("base64url"))
      .join("")
      .slice(0, 100);
    const [after] = checkBudgets({ ...build(release(["Cq0wLz1x", "Bp7Nn2a", "Cw7pL2z", "D0f9Tq1", "Bx4hY7pE"], { grow })), budgets: [budget] }).notes;
    expect(grow).toHaveLength(100);
    expect(left(before) - left(after)).toBeGreaterThan(70);
  });

  it("measure a library chunk the same whichever hash the library's build gave it", () => {
    const named = (library, own) => ({
      manifest: {
        [`../../packages/ui/dist/chunks/date-popup-${library}.js`]: { file: `assets/date-popup-${library}-${own}.js`, name: `date-popup-${library}` },
      },
      code: `import("./date-popup-${library}-${own}.js")`,
    });
    const steady = ({ manifest, code }) => steadyNames(manifest, () => [])(code);
    expect(steady(named("BqiVeANN", "DrD3H3o"))).toEqual(steady(named("CzLp0aQ1", "BmW8xr2")));
    expect(steady(named("BqiVeANN", "DrD3H3o"))).toMatch(/^import\("\.\/date-popup-[\w-]{8}-[\w-]{7}\.js"\)$/);
  });

  it("measure a shared chunk the same when the library module it's named after gets a new hash", () => {
    const shared = (library, own) => ({
      manifest: { [`_${own}.js`]: { file: `assets/${own}.js`, name: `list-${library}` } },
      sources: [`../../packages/ui/dist/chunks/list-${library}.js`, "../../src/kaeso/rows.tsx"],
      code: `import{t as e}from"./${own}.js";`,
    });
    const steady = ({ manifest, sources, code }) => steadyNames(manifest, () => sources)(code);
    expect(steady(shared("C0C5HKfy", "Dk2Lm9p"))).toEqual(steady(shared("Bw-7Tq2a", "CzR4n8x")));
  });

  it("know a file that two assets with the same bytes share by the one it's named after", () => {
    const shared = (hash) => {
      const small = "../../packages/ui/dist/brands/acme-small.9c354dc7.svg";
      const file = `assets/acme.9c354dc7-${hash}.svg`;
      return { [small]: { file, src: small }, "../../packages/ui/dist/brands/acme.9c354dc7.svg": { file, src: small } };
    };
    const steady = (hash) => steadyNames(shared(hash), () => [])(`"./acme.9c354dc7-${hash}.svg"`);
    expect(steady("B2grV-lW")).toEqual(steady("CzLp0aQ1"));
    expect(steady("B2grV-lW")).toMatch(/^"\.\/acme\.9c354dc7-[\w-]{8}\.svg"$/);
  });

  it("keep a stand-in's length and draw its letters as Rolldown draws a hash", () => {
    const drawn = Array.from({ length: 4000 }, (_, i) => standIn(`file ${i}`, 7));
    expect(drawn.every((h) => /^[\w-]{7}$/.test(h))).toBe(true);
    expect(new Set(drawn).size).toBe(drawn.length);
    expect(standIn("file 1", 7)).toBe(drawn[1]);
    expect(drawn.filter((h) => "BCD".includes(h[0])).length / drawn.length).toBeCloseTo(0.76, 1);
  });

  it("add to a route's first load in German what German loads first: the shell's and the route's texts, their loader and the library's texts", () => {
    const translated = {
      ...manifest,
      "src/i18n/translated.ts": {
        file: "assets/translated-Bq2Lw8x.js",
        name: "translated",
        isDynamicEntry: true,
        dynamicImports: ["../../packages/ui/dist/chunks/de-CdlagGzS.js"],
      },
      "../../packages/ui/dist/chunks/de-CdlagGzS.js": { file: "assets/de-CdlagGzS-Dm4Kq1p.js", name: "de-CdlagGzS", isDynamicEntry: true },
      "virtual:kaeso-catalog/de": { file: "assets/de-Bz7Rk2m.js", name: "de", isDynamicEntry: true },
      "virtual:kaeso-catalog/de-0": { file: "assets/de-0-Cy3Pn5w.js", name: "de-0", isDynamicEntry: true },
      "virtual:kaeso-catalog/de-1": { file: "assets/de-1-Dk8Tq4z.js", name: "de-1", isDynamicEntry: true },
    };
    const texts = Array.from({ length: 40 }, (_, i) => createHash("sha256").update(`text ${i}`).digest("hex")).join("");
    const { root, dist } = build({ manifest: translated, maps: gatesMap, contents: { "assets/de-0-Cy3Pn5w.js": `export default "${texts}";` } });
    const catalogs = (routes) => writeFileSync(join(dist, ".vite/catalogs.json"), JSON.stringify({ de: { shell: "assets/de-Bz7Rk2m.js", routes } }));
    const german = { ...budget, ceiling: 20, languages: { de: 20 } };
    catalogs({ "src/routes/page.tsx": "assets/de-0-Cy3Pn5w.js", "src/routes/other.tsx": "assets/de-1-Dk8Tq4z.js" });
    const { notes, problems } = checkBudgets({ root, dist, budgets: [german] });
    expect(problems).toEqual([]);
    expect(notes[1]).toMatch(/^budget: page \(de\): \d+\.\d kB gzipped JS; ceiling 20 kB ok, \d+ B left$/);
    const withRoute = left(notes[0]) - left(notes[1]);

    catalogs({});
    const withoutRoute = left(notes[0]) - left(checkBudgets({ root, dist, budgets: [german] }).notes[1]);
    expect(withRoute - withoutRoute).toBeGreaterThan(1000);
    expect(withoutRoute).toBeGreaterThan(3 * 20);
    expect(checkBudgets({ root, dist, budgets: [{ ...german, languages: { de: 0.1 } }] }).problems).toEqual([
      expect.stringMatching(/^budget: page \(de\): \d+\.\d kB gzipped JS; ceiling 0\.1 kB EXCEEDED by \d+ B$/),
    ]);
    expect(checkBudgets({ root, dist, budgets: [{ ...german, languages: { "zh-CN": 20 } }] }).problems).toEqual([
      "budget: page (zh-CN): the build has no catalogs in .vite/catalogs.json",
    ]);
    catalogs({ "src/routes/page.tsx": "assets/de-9-Bx0Lm2n.js" });
    expect(checkBudgets({ root, dist, budgets: [german] }).problems).toEqual(["budget: page (de): can't find the chunks that load its texts"]);
  });

  it("fail when it can't tell the content hash in a file name", () => {
    const { root, dist } = build({ manifest: { ...manifest, "_Cw7pL2z.js": { file: "assets/gates.js", name: "gates" } }, maps: gatesMap });
    expect(checkBudgets({ root, dist, budgets: [budget] }).problems).toEqual([
      "budget: can't tell the content hash in assets/gates.js; teach scripts/budget.mjs the file name pattern",
    ]);
  });
});
