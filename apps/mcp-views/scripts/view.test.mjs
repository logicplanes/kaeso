// @vitest-environment node
import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import { problems } from "./view.mjs";

const held = readFileSync(new URL("../../../crates/kaeso-server/assets/mcp-stats.html", import.meta.url), "utf8");

it("finds nothing wrong with the page the last release holds", () => {
  expect(problems(held)).toEqual([]);
});

it("names what a host would refuse to show or what the page must not do", () => {
  expect(problems(held.replace("</head>", '<link rel="stylesheet" href="https://example.com/a.css"></head>'))).toEqual([
    "it holds `<link `, and it must load nothing",
    'it holds `href="http`, and it must load nothing',
  ]);
  expect(problems(held.replace('<script type="module">', '<script type="module">0;'))[0]).toMatch(/^its policy doesn't allow its own script, /);
  expect(problems(held.replace("connect-src 'none'", "connect-src *"))).toEqual(["its policy lacks `connect-src 'none'`"]);
  expect(problems("")).toHaveLength(10);
});
