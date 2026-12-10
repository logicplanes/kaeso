import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { checkContent } from "./check.ts";
import { buildDocs, kaesoVersion, lastmodCommand, lastmodFileOf, markdownHash, pageHashes } from "./docs.ts";
import { lastmodCli, updateDocsLastmod } from "./lastmod.ts";

let root = "";
afterEach(() => root && rmSync(root, { recursive: true, force: true }));

function repo(files: Record<string, string>) {
  root = mkdtempSync(join(tmpdir(), "kaeso-docs-"));
  for (const [name, text] of Object.entries(files)) {
    const file = join(root, "content", name);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
  return root;
}
const page = (title: string, extra = "") => `---\ntitle: ${title}\ndescription: About ${title.toLowerCase()}.\n${extra}---\n\nText.\n`;
const everyLanguage = (files: Record<string, string>) =>
  Object.fromEntries(["en", "de", "zh-CN"].flatMap((l) => Object.entries(files).map(([name, text]) => [`${l}/${name}`, text])));

describe("buildDocs", () => {
  it("builds one site per language with the language's prefix and labels", () => {
    const docs = buildDocs(join(repo(everyLanguage({ "index.md": page("Start"), "guides/index.md": page("Guides", "order: 1\n") })), "content"), root, "1.4.0");
    expect(docs.problems).toEqual([]);
    expect(docs.sites.en.metas.map((m) => m.path)).toEqual(["/", "/guides"]);
    expect(docs.sites.de.metas.map((m) => m.path)).toEqual(["/de", "/de/guides"]);
    expect(docs.sites["zh-CN"].nav[0]?.items[0]).toEqual({ path: "/zh-CN", label: "简介", depth: 0 });
    expect(docs.sites.de.nav[1]?.items[0]?.label).toBe("Übersicht");
  });

  it("requires the same pages, in the same order, in every language", () => {
    const docs = buildDocs(
      join(
        repo({
          ...everyLanguage({ "index.md": page("Start") }),
          "en/keys.md": page("Keys", "order: 2\n"),
          "de/keys.md": page("Schlüssel", "order: 3\n"),
          "zh-CN/extra.md": page("Extra"),
        }),
        "content",
      ),
      root,
      "1.4.0",
    );
    expect(docs.problems).toEqual([
      "content/de/keys.md: its order is 3, but content/en/keys.md has 2; a translation keeps the English order",
      "content/zh-CN/keys.md: missing; translate content/en/keys.md",
      "content/zh-CN/extra.md: has no English page; add content/en/extra.md or remove it",
    ]);
  });

  it("keeps every page inside a language folder, and language folders out of English addresses", () => {
    const docs = buildDocs(
      join(repo({ ...everyLanguage({ "index.md": page("Start") }), "notes.md": page("Notes"), "en/de/index.md": page("Deutsch") }), "content"),
      root,
      "1.4.0",
    );
    expect(docs.problems).toContain("content/notes.md: put every page in a language folder (en, de, zh-CN)");
    expect(docs.problems.some((p) => p.startsWith("content/en/de/index.md: its address /de is where the Deutsch pages live"))).toBe(true);
  });

  it("names every drawing that no page draws any more", () => {
    repo(everyLanguage({ "index.md": page("Start") }));
    mkdirSync(join(root, "diagrams"));
    writeFileSync(join(root, "diagrams", "0123456789abcdef.light.svg"), "<svg></svg>");
    const docs = buildDocs(join(root, "content"), root, "1.4.0");
    expect(docs.diagramDir).toBe(join(root, "diagrams"));
    expect(docs.diagrams).toEqual([]);
    expect(docs.problems).toEqual([
      "diagrams/0123456789abcdef.light.svg: no page draws this diagram any more; run `pnpm --filter kaeso-docs diagrams` to remove it",
    ]);
  });

  it("names a missing content folder", () => {
    root = mkdtempSync(join(tmpdir(), "kaeso-docs-"));
    expect(buildDocs(join(root, "content"), root, "1.4.0").problems).toEqual(["content does not exist"]);
  });
});

describe("kaesoVersion", () => {
  it("is the version of the repository's package.json, which every release sets", () => {
    const docsRoot = join(import.meta.dirname, "..", "..");
    const { version } = JSON.parse(readFileSync(join(docsRoot, "..", "..", "package.json"), "utf8")) as { version: string };
    expect(kaesoVersion(docsRoot)).toBe(version);
  });
});

describe("checkContent", () => {
  it("counts the pages and languages when everything is in order", () => {
    repo(everyLanguage({ "index.md": page("Start"), "keys.md": page("Keys") }));
    expect(checkContent(root, "content", "1.4.0")).toEqual({ ok: true, lines: ["content: 2 pages in 3 languages, every link checked"] });
  });

  it("lists every problem with its file", () => {
    repo({ "en/index.md": page("Start") });
    const result = checkContent(root, "content", "1.4.0");
    expect(result.ok).toBe(false);
    expect(result.lines).toEqual([
      "content: 4 to fix in content/",
      "  content/de does not exist",
      "  content/zh-CN does not exist",
      "  content/de/index.md: missing; translate content/en/index.md",
      "  content/zh-CN/index.md: missing; translate content/en/index.md",
    ]);
  });
});

describe("the dates of the pages", () => {
  const files = () => everyLanguage({ "index.md": page("Start"), "guides/index.md": page("Guides", "order: 1\n") });

  it("are checked only where the content has a lastmod.json beside it", () => {
    const docs = buildDocs(join(repo(files()), "content"), root, "1.4.0");
    expect(docs.dates).toBeNull();
    expect(docs.problems).toEqual([]);
    expect(lastmodFileOf(join(root, "content"))).toBe(join(root, "lastmod.json"));
  });

  it("date a page when its Markdown changes, keep the others, and fail the check until they are dated", () => {
    repo(files());
    const first = updateDocsLastmod(root, "content", "1.4.0", { now: new Date("2026-11-21T08:00:00Z") });
    expect(first).toEqual({ file: "lastmod.json", changed: ["/guides", "/", "/de/guides", "/de", "/zh-CN/guides", "/zh-CN"], removed: [] });
    expect(checkContent(root, "content", "1.4.0").ok).toBe(true);
    writeFileSync(join(root, "content/de/guides/index.md"), page("Anleitungen", "order: 1\n"));
    const check = checkContent(root, "content", "1.4.0");
    expect(check.ok).toBe(false);
    expect(check.lines).toContain("  /de/guides changed since 2026-11-21, the date lastmod.json gives it");
    expect(check.lines).toContain("  run `pnpm --filter kaeso-docs lastmod` to date them");
    writeFileSync(join(root, "lastmod.json"), readFileSync(join(root, "lastmod.json"), "utf8").replace("{\n", "{\n<<<<<<< HEAD\n=======\n>>>>>>> other\n"));
    expect(checkContent(root, "content", "1.4.0").lines).toContain("  lastmod.json has a merge conflict");
    expect(updateDocsLastmod(root, "content", "1.4.0", { now: new Date("2026-12-10T08:00:00Z") }).changed).toEqual(["/de/guides"]);
    const docs = buildDocs(join(root, "content"), root, "1.4.0");
    expect(docs.problems).toEqual([]);
    expect(docs.dates?.["/de/guides"]).toBe("2026-12-10");
    expect(docs.dates?.["/guides"]).toBe("2026-11-21");
    expect(JSON.parse(readFileSync(join(root, "lastmod.json"), "utf8"))["/de/guides"]).toEqual({
      hash: pageHashes(docs.sites).get("/de/guides"),
      date: "2026-12-10",
      since: "1.4.0",
    });
    expect(readFileSync(join(root, "lastmod.json"), "utf8").split("\n")).toHaveLength(9);
  });

  it("don't change with a checkout's line endings", () => {
    expect(markdownHash("---\r\ntitle: Keys\r\n---\r\n\r\nText.\r\n")).toBe(markdownHash("---\ntitle: Keys\n---\n\nText.\n"));
    expect(markdownHash("Text.")).not.toBe(markdownHash("Text!"));
  });

  it("are written by the command, which says how many pages it dated", () => {
    repo({});
    const docsRoot = join(root, "apps/docs");
    writeFileSync(join(root, "package.json"), JSON.stringify({ version: "1.4.0" }));
    for (const [name, text] of Object.entries(files())) {
      mkdirSync(dirname(join(docsRoot, "pages", name)), { recursive: true });
      writeFileSync(join(docsRoot, "pages", name), text);
    }
    expect(lastmodCli(docsRoot, ["node", "lastmod.ts"], "pages")).toBe("lastmod: 6 pages dated, 0 removed, in lastmod.json");
    expect(lastmodCli(docsRoot, ["node", "lastmod.ts"], "pages")).toBe("lastmod: 0 pages dated, 0 removed, in lastmod.json");
    expect(lastmodCli(docsRoot, ["node", "lastmod.ts", "--seed"], "pages")).toBe("lastmod: 6 pages dated, 0 removed, in lastmod.json");
    expect(lastmodCommand("content")).toBe("pnpm --filter kaeso-docs lastmod");
    expect(lastmodCommand("e2e/fixtures/content")).toBe("KAESO_DOCS_CONTENT=e2e/fixtures/content pnpm --filter kaeso-docs lastmod");
  });

  it("can be seeded once from the last commit that touched each page", () => {
    repo(files());
    const env = { ...process.env, GIT_COMMITTER_DATE: "2026-10-17T12:00:00Z", GIT_AUTHOR_DATE: "2026-10-17T12:00:00Z" };
    const git = (...args: string[]) => execFileSync("git", args, { cwd: root, env });
    git("init", "-q");
    writeFileSync(join(root, "package.json"), JSON.stringify({ version: "1.3.2" }));
    git("add", "package.json", "content/en", "content/de");
    git("-c", "user.name=Kaeso", "-c", "user.email=owner@example.com", "commit", "-q", "-m", "Pages");
    updateDocsLastmod(root, "content", "1.4.0", { seed: true, now: new Date("2026-12-10T08:00:00Z") });
    const docs = buildDocs(join(root, "content"), root, "1.4.0");
    expect([docs.dates?.["/guides"], docs.dates?.["/de"], docs.dates?.["/zh-CN"]]).toEqual(["2026-10-17", "2026-10-17", "2026-12-10"]);
    expect(JSON.parse(readFileSync(join(root, "lastmod.json"), "utf8"))["/de"].since).toBe("1.3.2");
  });

  it("date a page by the release it went live with, once CHANGELOG.md has it", () => {
    root = mkdtempSync(join(tmpdir(), "kaeso-docs-"));
    const docsRoot = join(root, "apps/docs");
    for (const [name, text] of Object.entries(files())) {
      mkdirSync(dirname(join(docsRoot, "content", name)), { recursive: true });
      writeFileSync(join(docsRoot, "content", name), text);
    }
    updateDocsLastmod(docsRoot, "content", "1.4.0", { now: new Date("2026-12-10T08:00:00Z") });
    expect(buildDocs(join(docsRoot, "content"), docsRoot, "1.4.0").dates?.["/de"]).toBe("2026-12-10");
    writeFileSync(join(root, "CHANGELOG.md"), "## [Unreleased]\n\n## [1.5.0] - 2026-12-14\n\n## [1.4.0] - 2026-12-01\n");
    expect(buildDocs(join(docsRoot, "content"), docsRoot, "1.5.0").dates?.["/de"]).toBe("2026-12-14");
  });
});
