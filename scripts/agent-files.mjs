import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, posix, relative } from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");

export const PR_TEMPLATE = ".github/pull_request_template.md";
export const PR_SECTIONS = ["What people notice", "Security", "Testing", "Pictures"];

const PNPM_COMMANDS = new Set(
  "add approve-builds audit config create deploy dlx env exec fetch i import init install licenses link list ls outdated pack patch patch-commit prune publish rebuild remove run setup store unlink update up why".split(
    " ",
  ),
);
const WITH_VALUE = new Set(["--filter", "-F", "--dir", "-C", "--workspace-concurrency", "--reporter", "--loglevel"]);
const TOP_LEVEL = /^(?:crates|apps|packages|plugins|scripts|deploy|e2e|fuzz|patches|\.github|\.cargo|\.config|\.sqlx|\.oss-scanner)\//;

export function agentFiles(root = ROOT) {
  const listed = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard", "--", "*AGENTS.md", "*CLAUDE.md"], {
    cwd: root,
    encoding: "utf8",
  })
    .split("\n")
    .filter(Boolean)
    .filter((f) => !f.includes("node_modules/"));
  const fixed = ["CONTRIBUTING.md", "SECURITY.md", "SECURITY_MODEL.md", PR_TEMPLATE].filter((f) => existsSync(join(root, f)));
  return [...new Set([...listed, ...fixed])].filter((f) => existsSync(join(root, f))).sort();
}

export function slug(heading) {
  return heading
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\s_-]/gu, "")
    .replace(/\s/g, "-");
}

export function anchors(markdown) {
  const seen = new Map();
  const out = new Set();
  let fence = false;
  for (const line of markdown.split("\n")) {
    if (/^\s*```/.test(line)) fence = !fence;
    if (fence) continue;
    const m = /^#{1,6}\s+(.+?)\s*#*\s*$/.exec(line);
    if (!m) continue;
    const base = slug(m[1].replace(/`/g, ""));
    const n = seen.get(base) ?? 0;
    seen.set(base, n + 1);
    out.add(n === 0 ? base : `${base}-${n}`);
  }
  return out;
}

function withoutFences(markdown) {
  return markdown.replace(/^\s*```[^\n]*\n[\s\S]*?^\s*```\s*$/gm, "");
}

export function links(markdown) {
  const out = [];
  for (const m of withoutFences(markdown)
    .replace(/`[^`\n]+`/g, "")
    .matchAll(/\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g))
    out.push(m[1]);
  return out;
}

export function codeSpans(markdown) {
  const spans = [...withoutFences(markdown).matchAll(/`([^`\n]+)`/g)].map((m) => m[1]);
  const blocks = [...markdown.matchAll(/^\s*```(?:sh|bash|shell)?\s*\n([\s\S]*?)^\s*```\s*$/gm)].flatMap((m) => m[1].split("\n"));
  return [...spans, ...blocks].map((s) => s.trim()).filter(Boolean);
}

export function repositoryPaths(markdown) {
  return codeSpans(markdown)
    .filter((s) => /^[\w.@/-]+$/.test(s) && s.includes("/") && !s.includes("//") && !s.startsWith("@") && !s.startsWith("/"))
    .filter((s) => !/^[\w-]+\/[\w-]+$/.test(s) || TOP_LEVEL.test(s));
}

export function pnpmCommands(markdown) {
  const out = [];
  for (const span of codeSpans(markdown)) {
    parts: for (const part of span.split(/&&|;|\|/)) {
      const words = part
        .trim()
        .replace(/^(?:\w+=\S+\s+)+/, "")
        .split(/\s+/);
      if (words[0] !== "pnpm") continue;
      let i = 1;
      let filter;
      while (words[i]?.startsWith("-")) {
        const [option, value] = words[i].split(/=(.*)/s);
        if (["-r", "--recursive", "--dir", "-C"].includes(option)) continue parts;
        if (option === "--filter" || option === "-F") filter = value ?? words[i + 1];
        i += value === undefined && WITH_VALUE.has(option) ? 2 : 1;
      }
      const script = words[i];
      if (!script || PNPM_COMMANDS.has(script) || /[<…]/.test(script)) continue;
      out.push({ filter: filter?.replace(/^"|"$/g, ""), script });
    }
  }
  return out;
}

function packages(root) {
  const out = new Map();
  const dirs = ["apps", "packages"].flatMap((d) => (existsSync(join(root, d)) ? readdirSync(join(root, d)).map((n) => `${d}/${n}`) : []));
  for (const dir of ["", ...dirs]) {
    const file = join(root, dir, "package.json");
    if (!existsSync(file)) continue;
    const pkg = JSON.parse(readFileSync(file, "utf8"));
    out.set(dir === "" ? "" : pkg.name, new Set(Object.keys(pkg.scripts ?? {})));
  }
  return out;
}

function ignored(root, path) {
  try {
    execFileSync("git", ["check-ignore", "-q", "--no-index", path], { cwd: root });
    return true;
  } catch {
    return false;
  }
}

// A path counts as the repository's when it starts beside the file with a folder that is there, or at the root;
// anything else (a folder inside a table row's folder, a path on someone's machine) is prose.
export function missingPath(root, file, target) {
  const candidates = [];
  if (existsSync(join(root, posix.dirname(file), target.split("/")[0]))) candidates.push(posix.join(posix.dirname(file), target));
  if (TOP_LEVEL.test(target)) candidates.push(target);
  if (!candidates.length) return false;
  return !candidates.some((path) => {
    const bare = path.replace(/\/$/, "");
    return existsSync(join(root, bare)) || ignored(root, bare) || ignored(root, `${bare}/file`);
  });
}

function docsPage(root, url) {
  const m = /^https:\/\/docs\.kaeso\.app\/([^#?]+?)\/?(?:#(.+))?$/.exec(url);
  if (!m) return undefined;
  const base = join(root, "apps/docs/content/en", m[1]);
  const page = [`${base}.md`, join(base, "index.md")].find((p) => existsSync(p));
  return { page, anchor: m[2], path: m[1] };
}

export function problems(root = ROOT) {
  const found = [];
  const scripts = packages(root);
  const files = agentFiles(root);
  for (const file of files) {
    const text = readFileSync(join(root, file), "utf8");
    const say = (what) => found.push(`${file}: ${what}`);

    if (file.endsWith("AGENTS.md")) {
      const claude = join(dirname(file), "CLAUDE.md");
      if (!existsSync(join(root, claude)) || !readFileSync(join(root, claude), "utf8").includes("@AGENTS.md"))
        say(`has no ${claude} beside it that loads it with @AGENTS.md`);
      if (file !== "AGENTS.md" && file !== "packages/ui/AGENTS.md") {
        const up = relative(dirname(file), "AGENTS.md").split("\\").join("/");
        if (!links(text).some((l) => l.split("#")[0] === up)) say(`doesn't link the root rules (${up})`);
      }
    }

    for (const link of links(text)) {
      if (/^(?:mailto:|#)/.test(link)) continue;
      if (/^https?:/.test(link)) {
        const docs = docsPage(root, link);
        if (!docs) continue;
        if (!docs.page) say(`${link} names no page in apps/docs/content/en (${docs.path})`);
        else if (docs.anchor && !anchors(readFileSync(docs.page, "utf8")).has(docs.anchor)) say(`${link}: the page has no heading #${docs.anchor}`);
        continue;
      }
      const [target, anchor] = link.split("#");
      if (!target) continue;
      const path = posix.normalize(posix.join(posix.dirname(file), target));
      if (!existsSync(join(root, path))) {
        say(`links ${link}, which doesn't exist`);
        continue;
      }
      if (anchor && path.endsWith(".md") && statSync(join(root, path)).isFile() && !anchors(readFileSync(join(root, path), "utf8")).has(anchor))
        say(`links ${link}, whose page has no heading #${anchor}`);
    }

    for (const path of repositoryPaths(text)) {
      if (missingPath(root, file, path)) say(`names \`${path}\`, which doesn't exist`);
    }

    for (const { filter, script } of pnpmCommands(text)) {
      if (filter === undefined) {
        if (!scripts.get("")?.has(script)) say(`runs \`pnpm ${script}\`, which isn't a script in package.json`);
      } else if (!/[*.{}[\]!^]/.test(filter)) {
        const own = scripts.get(filter);
        if (!own) say(`runs \`pnpm --filter ${filter} ${script}\`, but no package is called ${filter}`);
        else if (!own.has(script)) say(`runs \`pnpm --filter ${filter} ${script}\`, which isn't a script of ${filter}`);
      }
    }
  }

  if (files.includes(PR_TEMPLATE)) {
    const headings = readFileSync(join(root, PR_TEMPLATE), "utf8")
      .split("\n")
      .filter((l) => l.startsWith("## "))
      .map((l) => l.slice(3).trim());
    for (const section of PR_SECTIONS) if (!headings.includes(section)) found.push(`${PR_TEMPLATE}: has no "## ${section}" section`);
  }
  return found;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const found = problems();
  for (const p of found) console.error(p);
  process.exit(found.length ? 1 : 0);
}
