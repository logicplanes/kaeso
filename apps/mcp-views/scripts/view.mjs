// `node scripts/view.mjs check` looks at the page `vite build` wrote to dist/ and says whether the gateway holds the same.
// `node scripts/view.mjs embed` also copies it to where the gateway takes it from. The Release workflow does that, so every
// release holds the page of its own sources; a pull request leaves the file alone, or it would conflict with every other
// one that changes the UI library.
import { createHash } from "node:crypto";
import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { wordmark } from "../../../packages/ui/src/components/logo/paths.ts";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const built = join(root, "dist", "index.html");
const held = join(root, "..", "..", "crates", "kaeso-server", "assets", "mcp-stats.html");

/** What is wrong with a page for a host that writes it into a sandboxed frame; crates/kaeso-server/src/mcp/stats.rs checks the page it holds the same way. */
export function problems(html) {
  const found = [];
  if (!html.startsWith("<!doctype html>")) found.push("it isn't an HTML document");
  if (!html.includes('<meta name="color-scheme" content="light dark" />')) found.push("it doesn't follow the host's light or dark theme");
  for (const outside of ["<script src", "<link ", 'src="http', 'href="http', "url(http", "@import", "eval("])
    if (html.includes(outside)) found.push(`it holds \`${outside}\`, and it must load nothing`);
  const scripts = html.split('<script type="module">').slice(1);
  if (scripts.length !== 1) found.push(`it has ${scripts.length} inline scripts instead of one`);
  for (const script of scripts) {
    const hash = createHash("sha256")
      .update(script.slice(0, script.indexOf("</script>")))
      .digest("base64");
    if (!html.includes(`script-src 'sha256-${hash}'`)) found.push(`its policy doesn't allow its own script, ${hash}`);
  }
  for (const directive of ["default-src", "connect-src", "frame-src", "object-src", "base-uri", "form-action"])
    if (!html.includes(`${directive} 'none'`)) found.push(`its policy lacks \`${directive} 'none'\``);
  if (html.includes("unsafe-eval")) found.push("its policy allows eval");
  if (!wordmark.paths.every((path) => html.includes(path))) found.push("it lacks a letter of the wordmark");
  return found;
}

function main(command) {
  if (command !== "check" && command !== "embed") throw new Error("usage: node scripts/view.mjs check | embed");
  const html = readFileSync(built, "utf8");
  const found = problems(html);
  if (found.length) throw new Error(`mcp-views: the page can't be shown:\n  ${found.join("\n  ")}`);
  const same = readFileSync(held, "utf8") === html;
  if (command === "embed") {
    if (!same) writeFileSync(held, html);
    return `mcp-views: the gateway ${same ? "already holds" : "now holds"} this page (${Math.round(html.length / 1024)} KiB)`;
  }
  return same
    ? "mcp-views: the gateway holds the page these sources build"
    : "mcp-views: the gateway holds the last release's page, and these sources build another one. The next release writes it; `pnpm --filter kaeso-mcp-views embed` does so here, to try it out.";
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const said = main(process.argv[2]);
  console.log(said);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${said}\n`);
}
