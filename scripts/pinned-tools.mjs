// Names the pinned tools that have a newer release and that Dependabot can't read:
//   node scripts/pinned-tools.mjs            what is behind
//   node scripts/pinned-tools.mjs --renew    also writes the newer version of a tool in NAMED_TAGS, with its checksums
// Needs gh, signed in. Finds them by how they are pinned, and stops at a pin it can't read, so that none goes unseen.
import { execFileSync } from "node:child_process";
import { appendFileSync, readFileSync, writeFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { pathToFileURL } from "node:url";

const DAY = 24 * 60 * 60 * 1000;
/** Dependabot's cooldown here: a release this young may still be withdrawn. */
export const COOLDOWN_DAYS = 7;
/** Left behind on purpose until the date, by tool. */
export const HELD = {
  "docker/compose": {
    until: "2027-01-19",
    why: "5.7.0 rebuilt how `up` replaces containers, which the updater relies on step by step; it moves with a test on a real machine",
  },
};
/** Moves within its major version only, by tool. */
const SAME_MAJOR = new Set(["nodejs/node", "pnpm/pnpm"]);
/** The repositories of the tools install-action takes that aren't cargo's. */
const INSTALL_ACTION = { "osv-scanner": "google/osv-scanner" };
/** What stands before the version in a tool's tags, where one repository releases several packages, by tool. */
const NAMED_TAGS = { "nextest-rs/nextest": "cargo-nextest-" };

const versionIn = (text) => /^["']?v?(\d+\.\d+\.\d+)["']?$/.exec(text ?? "")?.[1];
/** A tag of `tool` without the name before its version; undefined for another package's tag. */
function unnamed(tool, tag) {
  const name = NAMED_TAGS[tool] ?? "";
  return tag.startsWith(name) ? tag.slice(name.length) : undefined;
}
const numbers = (version) => version.split(".").map(Number);
const compare = (a, b) => numbers(a).reduce((order, n, i) => order || n - numbers(b)[i], 0);

// `$VERSION` and `${VERSION}` stand for the last value the file gives them above.
function read(ref, text, index) {
  const variable = /^v?\$\{?(\w+)\}?$/.exec(ref)?.[1];
  if (!variable) return { version: versionIn(ref), index };
  const given = [...text.slice(0, index).matchAll(new RegExp(String.raw`\b${variable}(?:=|:\s*)(\S+)`, "g"))].at(-1);
  return { version: versionIn(given?.[1]), index: given?.index ?? index };
}

/** Where a file names a release: the tool, and the version or the variable that holds it. */
function* refsIn(file, text) {
  const all = (pattern) => text.matchAll(pattern);
  if (file === ".node-version") yield { tool: "nodejs/node", ref: text.trim(), index: 0 };
  if (file === "package.json") for (const m of all(/"packageManager":\s*"pnpm@([^"+]+)/g)) yield { tool: "pnpm/pnpm", ref: m[1], index: m.index };
  if (file.endsWith("/project.yml")) {
    for (const m of all(/^ +url: https:\/\/github\.com\/([\w-]+\/[\w.-]+?)(?:\.git)?\n(?: *#.*\n)* +(.*)$/gm))
      yield { tool: m[1], ref: /^exactVersion: (\S+)$/.exec(m[2])?.[1] ?? m[2], index: m.index + m[0].lastIndexOf(m[2]) };
  }
  for (const m of all(/github\.com\/([\w.-]+\/[\w.-]+)\/releases\/download\/((?:\$\{\{(?:[^}\n]|\}(?!\}))*\}\}|(?!\$\{\{)[^/\s"'`])+)\//g))
    yield { tool: m[1], ref: unnamed(m[1], m[2]), index: m.index };
  for (const m of all(/raw\.githubusercontent\.com\/([\w.-]+\/[\w.-]+)\/(v?\d[^/\s]*)\//g)) yield { tool: m[1], ref: m[2], index: m.index };
  for (const m of all(/get\.helm\.sh\/helm-([^/\s]+?)-(?:linux|darwin|windows)/g)) yield { tool: "helm/helm", ref: m[1], index: m.index };
  for (const m of all(/dl\.k8s\.io\/release\/([^/\s"']+)\//g)) yield { tool: "kubernetes/kubernetes", ref: m[1], index: m.index };
  for (const m of all(/\bcargo install((?:[^\n\\&|;]|\\\n)*)/g)) {
    const words = m[1]
      .replaceAll("\\\n", " ")
      .replace(/--version[ =]/, "@")
      .split(/\s+/);
    const [crate, own] = (words.find((word) => /^[a-z]/i.test(word)) ?? "").split("@");
    const ref = own ?? words.find((word) => word.startsWith("@"))?.slice(1);
    if (ref !== undefined) yield { tool: `crate ${crate}`, ref, index: m.index };
  }
  if (file.startsWith(".github/")) {
    for (const m of all(/^[ \t]*tool:\s*(.*)$/gm)) {
      if (/^[|>]/.test(m[1])) yield { tool: "install-action's list", ref: m[1], index: m.index + m[0].indexOf("tool:") };
      for (const [name, ref] of m[1].split(/[\s,]+/).map((tool) => tool.split("@"))) {
        if (ref === undefined) continue;
        const tool = name.startsWith("cargo-") ? `crate ${name}` : INSTALL_ACTION[name];
        yield { tool: tool ?? name, ref: tool && ref, index: m.index + m[0].indexOf("tool:") };
      }
    }
  }
}

/** Every pin of a file: the tool, its version and the line that says it. */
export function pinned(file, text) {
  const pins = [];
  for (const { tool, ref, index } of refsIn(file, text)) {
    // Kaeso's own releases, also in a script that runs in any repository's place.
    if (tool === "logicplanes/kaeso") continue;
    const found = read(ref ?? "", text, index);
    const line = text.slice(0, found.index).split("\n").length;
    if (!found.version) throw new Error(`${file}:${line}: can't tell which release of ${tool} this is; teach scripts/pinned-tools.mjs to read it`);
    pins.push({ tool, version: found.version, file, line });
  }
  return pins;
}

/** Every pin of the repository, one for each line that states a version. */
export function pinsOfTheRepository() {
  const shapes = String.raw`releases/download/|raw\.githubusercontent\.com|get\.helm\.sh/|dl\.k8s\.io/|cargo install|^\s*tool:`;
  const git = (...args) => execFileSync("git", args, { encoding: "utf8" }).split("\n").filter(Boolean);
  // The registry of logos names where each owner publishes its file, which is no tool.
  const others = [":!*.md", ":!*.test.mjs", ":!e2e/**/test_*.py", ":!scripts/pinned-tools.mjs", ":!packages/ui/brand-assets.json"];
  const files = new Set([...git("grep", "-lIE", shapes, "--", ".", ...others), ...git("ls-files", "--", ".node-version", "package.json", "*/project.yml")]);
  const pins = [...files].flatMap((file) => pinned(file, readFileSync(file, "utf8")));
  return [...new Map(pins.map((pin) => [`${pin.file}:${pin.line}:${pin.tool}`, pin])).values()];
}

/** The newest stable release that is old enough, of `releases` with a `tag` and the time it was `published`. */
export function newest(tool, version, releases, now) {
  const line = releases
    .map(({ tag, published }) => ({ version: versionIn(unnamed(tool, tag)), published: published.slice(0, 10), at: Date.parse(published) }))
    .filter((release) => release.version && (!SAME_MAJOR.has(tool) || numbers(release.version)[0] === numbers(version)[0]));
  // Without this, a project that names its releases differently would look up to date for ever.
  if (line.length === 0) throw new Error(`none of the ${releases.length} newest releases of ${tool} can be compared with ${version}`);
  return line.filter((release) => now - release.at >= COOLDOWN_DAYS * DAY).sort((a, b) => compare(b.version, a.version))[0];
}

/** What there is to say about each pin: `behind`, `held` or `current`. */
export async function look(pins, { releasesOf, now, held = HELD }) {
  const releases = new Map();
  for (const tool of new Set(pins.map((pin) => pin.tool))) releases.set(tool, await releasesOf(tool));
  return pins.map((pin) => {
    const latest = newest(pin.tool, pin.version, releases.get(pin.tool), now);
    if (!latest || compare(latest.version, pin.version) <= 0) return { ...pin, state: "current" };
    const hold = held[pin.tool];
    return { ...pin, latest, state: hold && now < Date.parse(hold.until) ? "held" : "behind", hold };
  });
}

export function report(found) {
  const rows = found
    .filter((pin) => pin.state !== "current")
    .map((pin) => {
      const renews = pin.tool in NAMED_TAGS ? "`node scripts/pinned-tools.mjs --renew` writes it, with its checksums" : "";
      const why = pin.state === "held" ? `held until ${pin.hold.until}: ${pin.hold.why}` : renews;
      return `| ${pin.tool} | ${pin.version} | ${pin.latest.version} (${pin.latest.published}) | \`${pin.file}:${pin.line}\` | ${why} |`;
    });
  const current = `${found.filter((pin) => pin.state === "current").length} of ${found.length} pins are on the newest release that is at least ${COOLDOWN_DAYS} days old.`;
  return rows.length === 0 ? current : [`${current}\n`, "| Tool | Pinned | Newest | Where | |", "| --- | --- | --- | --- | --- |", ...rows].join("\n");
}

/** `text` with `version` of a tool in NAMED_TAGS, and with the checksum `sumOf` gives for each `triple=…; sha=…`. */
export async function renewed(text, { tool, version, to }, sumOf) {
  const name = NAMED_TAGS[tool];
  const sums = [...text.matchAll(/\btriple=([\w-]+); sha=([0-9a-f]{64})\b/g)];
  if (!text.includes(name + version) || sums.length === 0) throw new Error(`can't find ${name}${version} and its checksums`);
  let out = text.replaceAll(name + version, name + to);
  for (const [pair, triple, old] of sums) {
    const sum = /^([0-9a-f]{64})\b/.exec(await sumOf(triple))?.[1];
    if (!sum) throw new Error(`${name}${to} has no checksum for ${triple}`);
    out = out.replace(pair, pair.replace(old, sum));
  }
  return out;
}

async function patiently(ask) {
  for (let left = 4; ; left--) {
    try {
      return await ask();
    } catch (error) {
      if (left === 0) throw error;
      await sleep(5_000);
    }
  }
}

/** The stable versions in a crate's file of the crates.io index. */
export const cratesReleases = (index) =>
  index
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line))
    .filter((version) => !version.yanked && version.pubtime)
    .map((version) => ({ tag: version.vers, published: version.pubtime }));

/** The stable releases in GitHub's answer. */
export const githubReleases = (answer) =>
  answer.data.repository.releases.nodes
    .filter((release) => !release.isDraft && !release.isPrerelease)
    .map((release) => ({ tag: release.tagName, published: release.publishedAt }));

// The REST API sends every file and note of a release, up to 27 MB for 100 of them, and then often runs out of time.
const QUERY = `query($owner: String!, $name: String!) { repository(owner: $owner, name: $name) {
  releases(first: 100, orderBy: {field: CREATED_AT, direction: DESC}) { nodes { tagName publishedAt isDraft isPrerelease } } } }`;

const releasesOf = (tool) =>
  patiently(async () => {
    if (tool.startsWith("crate ")) {
      const crate = tool.slice("crate ".length);
      const answer = await fetch(`https://index.crates.io/${crate.slice(0, 2)}/${crate.slice(2, 4)}/${crate}`);
      if (!answer.ok) throw new Error(`crates.io answered ${answer.status} for ${tool}`);
      return cratesReleases(await answer.text());
    }
    const [owner, name] = tool.split("/");
    const args = ["api", "graphql", "-f", `query=${QUERY}`, "-f", `owner=${owner}`, "-f", `name=${name}`];
    return githubReleases(JSON.parse(execFileSync("gh", args, { encoding: "utf8" })));
  });

const publishedSum = (tool, version) => (triple) =>
  patiently(async () => {
    const tag = NAMED_TAGS[tool] + version;
    const answer = await fetch(`https://github.com/${tool}/releases/download/${tag}/${tag}-${triple}.sha256`);
    if (!answer.ok) throw new Error(`GitHub answered ${answer.status} for the checksum of ${tag} for ${triple}`);
    return answer.text();
  });

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const found = await look(pinsOfTheRepository(), { releasesOf, now: Date.now() });
  const text = report(found);
  console.log(text);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, `${text}\n`);
  let behind = found.filter((pin) => pin.state === "behind");
  if (process.argv.includes("--renew")) {
    // Also at the newest version, so that a checksum that isn't the published one shows as a change.
    for (const pin of found.filter(({ tool, state }) => tool in NAMED_TAGS && state !== "held")) {
      const to = pin.latest?.version ?? pin.version;
      writeFileSync(pin.file, await renewed(readFileSync(pin.file, "utf8"), { ...pin, to }, publishedSum(pin.tool, to)));
      console.log(`${pin.file}: ${pin.tool} ${to} with the checksums it publishes`);
    }
    behind = behind.filter((pin) => !(pin.tool in NAMED_TAGS));
  }
  if (process.env.GITHUB_ACTIONS) {
    for (const pin of behind)
      console.log(
        `::error file=${pin.file},line=${pin.line},title=${pin.tool} ${pin.latest.version} is out::${pin.version} is pinned here; ${pin.latest.version} came out on ${pin.latest.published}.`,
      );
  }
  if (behind.length > 0) process.exitCode = 1;
}
