import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";

import { llmsIndex, markdownFile, markdownUrl, pageMarkdown } from "./agents.ts";
import { buildSite } from "./site.ts";

let root = "";
afterEach(() => rmSync(root, { recursive: true, force: true }));

const page = (title: string, description: string, body: string, extra = "") => `---\ntitle: ${title}\ndescription: ${description}\n${extra}---\n\n${body}\n`;

function site(files: Record<string, string>, prefix = "") {
  root = mkdtempSync(join(tmpdir(), "kaeso-docs-agents-"));
  for (const [name, text] of Object.entries(files)) {
    const file = join(root, "content", name);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, text);
  }
  return buildSite(join(root, "content"), root, {
    prefix,
    labels: { home: "Introduction", overview: "Overview" },
    version: "1.4.0",
    diagrams: join(root, "diagrams"),
  });
}

const FILES = {
  "index.md": page("What is Kaeso", "Kaeso is a gateway you run yourself.", "Start with the [quick start](start/quick.md)."),
  "faq.md": page("Questions", "Short answers.", "Text."),
  "start/index.md": page(
    "Get started",
    "Where to begin.",
    "# Get started\n\nRead [the home page](../index.md#top) or [Kaeso](https://kaeso.app).",
    "order: 1\n",
  ),
  "start/quick.md": page(
    "Quick start",
    "Install Kaeso {{version}}.",
    ['See [keys](../faq.md "Questions"), [below](#next) and [a file](sample.toml).', "", "```sh", "echo [not a link](../faq.md)", "```", "", "## Next"].join(
      "\n",
    ),
  ),
};

describe("Markdown for agents", () => {
  it("names a page's Markdown file after its address", () => {
    expect(markdownFile("/")).toBe("index.md");
    expect(markdownFile("/de")).toBe("de.md");
    expect(markdownFile("/start/quick")).toBe("start/quick.md");
    expect(markdownUrl("https://docs.kaeso.app/", "/start/quick")).toBe("https://docs.kaeso.app/start/quick.md");
  });

  it("writes a page with its title, the version and links to the other pages' Markdown", () => {
    const s = site(FILES);
    const quick = s.pages.find((p) => p.path === "/start/quick");
    if (!quick) throw new Error("no quick start");
    expect(pageMarkdown(s, quick, "https://docs.kaeso.app")).toBe(
      [
        "# Quick start",
        "",
        'See [keys](https://docs.kaeso.app/faq.md "Questions"), [below](#next) and [a file](sample.toml).',
        "",
        "```sh",
        "echo [not a link](../faq.md)",
        "```",
        "",
        "## Next",
        "",
      ].join("\n"),
    );
  });

  it("points a file the site publishes at its published address", () => {
    const s = site(FILES);
    const quick = s.pages.find((p) => p.path === "/start/quick");
    if (!quick) throw new Error("no quick start");
    const published = (file: string) => (file === "content/start/sample.toml" ? "https://docs.kaeso.app/assets/sample-1a2b.toml" : undefined);
    expect(pageMarkdown(s, quick, "https://docs.kaeso.app", published)).toContain("[a file](https://docs.kaeso.app/assets/sample-1a2b.toml)");
  });

  it("keeps a page's own first heading and its anchors", () => {
    const s = site(FILES, "/de");
    const start = s.pages.find((p) => p.path === "/de/start");
    if (!start) throw new Error("no overview");
    expect(pageMarkdown(s, start, "https://docs.kaeso.app")).toBe(
      "# Get started\n\nRead [the home page](https://docs.kaeso.app/de.md#top) or [Kaeso](https://kaeso.app).\n",
    );
  });

  it("lists every page by section in llms.txt, with the home page's description first", () => {
    expect(llmsIndex(site(FILES), "Kaeso documentation", "https://docs.kaeso.app")).toBe(
      [
        "# Kaeso documentation",
        "",
        "> Kaeso is a gateway you run yourself.",
        "",
        "## Introduction",
        "",
        "- [What is Kaeso](https://docs.kaeso.app/index.md): Kaeso is a gateway you run yourself.",
        "- [Questions](https://docs.kaeso.app/faq.md): Short answers.",
        "",
        "## Get started",
        "",
        "- [Get started](https://docs.kaeso.app/start.md): Where to begin.",
        "- [Quick start](https://docs.kaeso.app/start/quick.md): Install Kaeso 1.4.0.",
        "",
      ].join("\n"),
    );
  });
});
