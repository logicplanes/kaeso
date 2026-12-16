import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { builtFile, caption, fileName, fill, pages, parseOptions, slug, table, variants } from "./shots-plan.mjs";

describe("parseOptions", () => {
  it("takes before from dev and shoots WebKit in light and dark, at phone and desktop width, in English", () => {
    const o = parseOptions(["/orgs/{org}/projects/{project}/keys"]);
    expect(o).toMatchObject({
      before: "origin/dev",
      after: undefined,
      paths: ["/orgs/{org}/projects/{project}/keys"],
      widths: ["phone", "desktop"],
      themes: ["light", "dark"],
      languages: ["en"],
      browsers: ["webkit"],
      project: "Checkout assistant",
      fullPage: false,
    });
  });

  it("reads lists, a running console and an assets address", () => {
    const o = parseOptions([
      "/settings/account",
      "--languages",
      "en,de,zh-CN",
      "--browsers=webkit,chromium",
      "--widths",
      "narrow",
      "--before",
      "http://127.0.0.1:3001",
      "--after",
      "http://localhost:3000",
      "--assets",
      "https://example.com/shots/",
      "--full-page",
    ]);
    expect(o).toMatchObject({
      before: "http://127.0.0.1:3001",
      after: "http://localhost:3000",
      languages: ["en", "de", "zh-CN"],
      browsers: ["webkit", "chromium"],
      widths: ["narrow"],
      assets: "https://example.com/shots",
      fullPage: true,
    });
  });

  it("refuses what it can't shoot, saying what it takes", () => {
    expect(() => parseOptions([])).toThrow("Name at least one console address, or a plan with --plan.");
    expect(() => parseOptions(["keys"])).toThrow("A console address starts with /; got keys");
    expect(() => parseOptions(["/", "--languages", "fr"])).toThrow("--languages takes en, de, zh-CN; got fr");
    expect(() => parseOptions(["/", "--browsers", "firefox"])).toThrow("--browsers takes webkit, chromium; got firefox");
    expect(() => parseOptions(["/", "--widths", ""])).toThrow("--widths takes phone, narrow, desktop; got ");
    expect(() => parseOptions(["/", "--after", "origin/dev"])).toThrow("--after takes the address of a running console; got origin/dev");
  });

  it("answers --help without needing a page", () => {
    expect(parseOptions(["--help"])).toEqual({ help: true });
  });
});

describe("pages", () => {
  it("names each page by its address without ids and keeps plan pages first", () => {
    const prepare = async () => undefined;
    expect(pages(["/orgs/{org}/projects/{project}/keys", "/settings/account?tab=1"], [{ name: "Key dialog", path: "/orgs/{org}", prepare }])).toEqual([
      { name: "key-dialog", path: "/orgs/{org}", prepare },
      { name: "keys", path: "/orgs/{org}/projects/{project}/keys" },
      { name: "settings-account", path: "/settings/account?tab=1" },
    ]);
    expect(slug("/")).toBe("home");
  });

  it("refuses two pages of one name and a plan page without an address", () => {
    expect(() => pages(["/orgs/{org}/keys", "/orgs/{org}/keys?view=all"])).toThrow("Two pages are called keys; give one of them its own name.");
    expect(() => pages([], [{ name: "Broken" }])).toThrow("The page broken needs a path that starts with /.");
  });
});

describe("fill", () => {
  it("puts the seeded organization and project into an address", () => {
    expect(fill("/orgs/{org}/projects/{project}/keys", { org: "org_1", project: "prj_2" })).toBe("/orgs/org_1/projects/prj_2/keys");
  });

  it("says what to run when the stack has no seeded data", () => {
    expect(() => fill("/orgs/{org}/projects/{project}", { org: "org_1" })).toThrow(
      "/orgs/{org}/projects/{project} names {project}, but the stack has no seeded project; run pnpm seed.",
    );
  });
});

describe("variants and the table", () => {
  const options = { browsers: ["webkit"], widths: ["phone", "desktop"], themes: ["light", "dark"], languages: ["en"] };

  it("shoots every combination once, in a stable order", () => {
    expect(variants(options).map(({ width, theme }) => `${width}-${theme}`)).toEqual(["phone-light", "phone-dark", "desktop-light", "desktop-dark"]);
    expect(fileName({ name: "keys" }, { browser: "webkit", width: "phone", theme: "dark", language: "zh-CN" })).toBe("keys-phone-dark-zh-CN-webkit.png");
  });

  it("captions a row only by what differs between rows", () => {
    const one = { widths: 1, themes: 1, languages: 1, browsers: 1 };
    const v = { browser: "webkit", width: "desktop", theme: "dark", language: "de" };
    expect(caption(v, one)).toBe("Desktop, dark");
    expect(caption(v, { ...one, themes: 2, languages: 3 })).toBe("Dark, German");
    expect(caption(v, { widths: 2, themes: 2, languages: 3, browsers: 2 })).toBe("Desktop, dark, German, WebKit");
  });

  it("writes one before/after table per page, phones narrower, with pictures at their published address", () => {
    const md = table([{ name: "keys" }], { ...options, assets: "https://example.com/pr" });
    expect(md).toBe(
      [
        "#### keys",
        "",
        "| | Before | After |",
        "| --- | --- | --- |",
        '| Phone, light | <img src="https://example.com/pr/before/keys-phone-light-en-webkit.png" width="200" alt="Before"> | <img src="https://example.com/pr/after/keys-phone-light-en-webkit.png" width="200" alt="After"> |',
        '| Phone, dark | <img src="https://example.com/pr/before/keys-phone-dark-en-webkit.png" width="200" alt="Before"> | <img src="https://example.com/pr/after/keys-phone-dark-en-webkit.png" width="200" alt="After"> |',
        '| Desktop, light | <img src="https://example.com/pr/before/keys-desktop-light-en-webkit.png" width="420" alt="Before"> | <img src="https://example.com/pr/after/keys-desktop-light-en-webkit.png" width="420" alt="After"> |',
        '| Desktop, dark | <img src="https://example.com/pr/before/keys-desktop-dark-en-webkit.png" width="420" alt="Before"> | <img src="https://example.com/pr/after/keys-desktop-dark-en-webkit.png" width="420" alt="After"> |',
        "",
      ].join("\n"),
    );
    expect(table([{ name: "keys" }], options)).toContain('<img src="before/keys-phone-light-en-webkit.png"');
  });
});

describe("builtFile", () => {
  const root = mkdtempSync(join(tmpdir(), "kaeso-shots-plan-"));
  const dist = join(root, "dist-1");
  mkdirSync(join(dist, "assets"), { recursive: true });
  mkdirSync(join(root, "dist-1x"));
  for (const file of ["index.html", "assets/app.js", "favicon.svg"]) writeFileSync(join(dist, file), file);
  writeFileSync(join(root, "dist-1x/secret.txt"), "not the console's");
  writeFileSync(join(root, "outside.txt"), "not the console's");
  afterAll(() => rmSync(root, { recursive: true, force: true }));

  it("answers the console's own files, and its page for every route", () => {
    expect(builtFile(dist, "/assets/app.js")).toBe(join(dist, "assets/app.js"));
    expect(builtFile(dist, "/favicon.svg")).toBe(join(dist, "favicon.svg"));
    expect(builtFile(dist, "/orgs/org_1/projects/prj_2/keys")).toBe(join(dist, "index.html"));
    expect(builtFile(dist, "/assets")).toBe(join(dist, "index.html"));
    expect(builtFile(dist, "/")).toBe(join(dist, "index.html"));
  });

  it("never answers a file outside the console's folder, however the address is written", () => {
    for (const path of [
      "/../outside.txt",
      "/..%2Foutside.txt",
      "/%2E%2E/outside.txt",
      "/..%2Fdist-1x%2Fsecret.txt",
      "/assets/..%2F..%2Foutside.txt",
      "/%E0%A4%A",
    ])
      expect(builtFile(dist, path)).toBe(join(dist, "index.html"));
  });
});
