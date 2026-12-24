import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { test } from "node:test";

// The gateway's own tests (crates/kaeso-server/src/mcp/stats.rs) check the same, but a change to the UI library, which
// writes this file anew, doesn't run them.
const html = readFileSync(new URL("../crates/kaeso-server/assets/mcp-stats.html", import.meta.url), "utf8");

test("the MCP view the gateway ships is one document that loads nothing", () => {
  assert.match(html, /^<!doctype html>/);
  assert.ok(html.includes('<meta name="color-scheme" content="light dark" />'));
  for (const outside of ["<script src", "<link ", 'src="http', 'href="http', "url(http", "@import", "eval("]) assert.ok(!html.includes(outside), outside);
});

test("its inline script is the only one its policy allows", () => {
  const scripts = html.split('<script type="module">').slice(1);
  assert.equal(scripts.length, 1);
  const hash = createHash("sha256")
    .update(scripts[0].slice(0, scripts[0].indexOf("</script>")))
    .digest("base64");
  assert.ok(html.includes(`script-src 'sha256-${hash}'`), `the policy names another script than ${hash}`);
  for (const directive of ["default-src", "connect-src", "frame-src", "object-src", "base-uri", "form-action"])
    assert.ok(html.includes(`${directive} 'none'`), directive);
  assert.ok(!html.includes("unsafe-eval"));
});
