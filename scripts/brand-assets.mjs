import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, extname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

export const root = join(dirname(fileURLToPath(import.meta.url)), "..");
export const REGISTRY = "packages/ui/brand-assets.json";

export const KINDS = ["provider-mark", "model-maker-mark", "client-mark", "source-mark", "deploy-button", "icon", "font", "recording", "kaeso-drawing"];
export const CONTEXTS = ["interface", "documentation", "deploy-button", "promotional"];
export const ORIGINALITY = ["simple", "stylized", "pictorial", "not-applicable"];
export const STATES = {
  trademark: [
    "expressly-authorized",
    "authorized-with-conditions",
    "statutory-basis",
    "pending-review",
    "permission-requested",
    "permission-denied",
    "permission-revoked",
    "not-applicable",
  ],
  copyright: [
    "expressly-authorized",
    "authorized-with-conditions",
    "open-license",
    "no-protection-assessed",
    "own-work",
    "pending-review",
    "permission-requested",
    "permission-denied",
    "permission-revoked",
    "not-applicable",
  ],
  contract: ["not-applicable", "no-restriction-found", "permits", "restricts-unconfirmed", "restricts"],
  distribution: ["included", "excluded"],
  permission: ["not-needed", "not-requested", "drafted", "requested", "granted", "denied", "revoked"],
};

// The states under which an asset may ship. A trade mark limitation such as Art. 14(1)(c) EUTMR is no copyright licence,
// so each dimension has to clear on its own.
const CLEARS = {
  trademark: new Set(["expressly-authorized", "authorized-with-conditions", "statutory-basis", "not-applicable"]),
  copyright: new Set(["expressly-authorized", "authorized-with-conditions", "open-license", "no-protection-assessed", "own-work", "not-applicable"]),
};
const OPEN_LICENSES = new Set(["MIT", "Apache-2.0", "CC0-1.0", "OFL-1.1"]);
const EXPRESS = new Set(["expressly-authorized", "authorized-with-conditions"]);
// Provider logos are held back while Kaeso clarifies their use with each provider: these kinds ship only with the owner's
// permission on record. OpenTelemetry's source mark isn't an AI company's, so source marks keep the general rules.
const NEED_PERMISSION = new Set(["provider-mark", "model-maker-mark", "client-mark"]);
const ADDRESS = /[^\s@]+@[^\s@]+\.[^\s@]+/;
const TRADE_MARK_LAW = /MarkenG|EUTMR|2017\/1001|2015\/2436|Lanham|1125|nominative|Trade Marks Act/i;
const SHA256 = /^[0-9a-f]{64}$/;
const DATE = /^\d{4}-\d{2}-\d{2}$/;
const ID = /^[a-z0-9]+(-[a-z0-9]+)*$/;

// Hosts that serve other companies' logos. Kaeso ships the artwork it may ship and never loads a logo from elsewhere.
export const LOGO_HOSTS = [
  "logo.clearbit.com",
  "img.logo.dev",
  "icon.horse",
  "www.google.com/s2/favicons",
  "t0.gstatic.com/faviconV2",
  "cdn.simpleicons.org",
  "simpleicons.org/icons",
  "registry.npmmirror.com/@lobehub",
  "unpkg.com/@lobehub",
  "cdn.jsdelivr.net/npm/@lobehub",
  "cdn.jsdelivr.net/npm/simple-icons",
  "unpkg.com/simple-icons",
  "www.gstatic.com/images/branding",
];

export const sha256 = (data) => createHash("sha256").update(data).digest("hex");

const filled = (value) => typeof value === "string" && value.trim().length > 0;
const isState = (dimension, value) => STATES[dimension].includes(value);

/** Every problem with the registry's own data, each as a sentence that names the asset. */
export function validate(registry) {
  const problems = [];
  const fail = (id, message) => problems.push(`${id}: ${message}`);
  if (registry?.version !== 1) problems.push("registry: version must be 1");
  if (!DATE.test(registry?.reviewed ?? "")) problems.push("registry: reviewed must be a date");
  const assets = Array.isArray(registry?.assets) ? registry.assets : [];
  if (!assets.length) problems.push("registry: no assets");
  const ids = new Set();
  const usesSeen = new Set();
  for (const asset of assets) {
    const id = asset?.id ?? "(no id)";
    if (!ID.test(id)) fail(id, "id must be lowercase words joined by hyphens");
    if (ids.has(id)) fail(id, "id is used twice");
    ids.add(id);
    for (const field of ["owner", "product", "rightsHolder", "fallback", "maintainer"]) if (!filled(asset[field])) fail(id, `${field} is missing`);
    if (!KINDS.includes(asset.kind)) fail(id, `kind ${asset.kind} is unknown`);
    if (!DATE.test(asset.verified ?? "")) fail(id, "verified must be a date");
    if (!DATE.test(asset.nextReview ?? "") || asset.nextReview <= asset.verified) fail(id, "nextReview must be a date after verified");
    if (!Array.isArray(asset.contexts) || asset.contexts.some((c) => !CONTEXTS.includes(c))) fail(id, "contexts must list known contexts");
    if (!Array.isArray(asset.questions)) fail(id, "questions must be a list");
    if (!filled(asset.source?.description)) fail(id, "source.description is missing");
    if (!Array.isArray(asset.modifications)) fail(id, "modifications must be a list");

    const { trademark, copyright, contract, distribution, permission } = asset;
    if (!isState("trademark", trademark?.status)) fail(id, `trademark.status ${trademark?.status} is unknown`);
    if (!isState("copyright", copyright?.status)) fail(id, `copyright.status ${copyright?.status} is unknown`);
    if (!isState("contract", contract?.status)) fail(id, `contract.status ${contract?.status} is unknown`);
    if (!isState("distribution", distribution?.status)) fail(id, `distribution.status ${distribution?.status} is unknown`);
    if (!isState("permission", permission?.state)) fail(id, `permission.state ${permission?.state} is unknown`);
    if (!ORIGINALITY.includes(copyright?.originality)) fail(id, `copyright.originality ${copyright?.originality} is unknown`);
    for (const [name, part] of [
      ["trademark", trademark],
      ["copyright", copyright],
      ["contract", contract],
      ["distribution", distribution],
    ])
      if (!filled(part?.basis)) fail(id, `${name}.basis is missing`);
    if (filled(copyright?.basis) && TRADE_MARK_LAW.test(copyright.basis)) fail(id, "copyright.basis cites trade mark law, which licenses no artwork");
    if (trademark?.status === "statutory-basis" && !TRADE_MARK_LAW.test(trademark.basis ?? ""))
      fail(id, "trademark.basis must name the statutory provision it relies on");
    if (copyright?.status === "open-license") {
      if (!OPEN_LICENSES.has(copyright.license)) fail(id, `copyright.license ${copyright.license} is not an open licence Kaeso can pass on`);
      if (!filled(copyright.notice)) fail(id, "copyright.notice is missing for an open licence");
    }
    if (["contract.restricts", "contract.restricts-unconfirmed"].includes(`contract.${contract?.status}`) && !filled(contract?.terms))
      fail(id, "contract.terms must link the terms that restrict the mark");
    if (["granted", "denied", "revoked"].includes(permission?.state) && !filled(permission?.evidence))
      fail(id, `permission.evidence must reference the written ${permission.state === "granted" ? "permission" : "answer"}`);
    if (["drafted", "requested"].includes(permission?.state) && !filled(permission?.channel)) fail(id, "permission.channel is missing");
    if (ADDRESS.test(permission?.channel ?? "") || ADDRESS.test(permission?.evidence ?? ""))
      fail(id, "permission names the kind of channel and a private reference, never an address");
    if (asset.contexts?.includes("promotional") && !EXPRESS.has(trademark?.status) && trademark?.status !== "not-applicable")
      fail(id, "promotional use needs the owner's own permission, not only a statutory limitation");

    const uses = Array.isArray(asset.uses) ? asset.uses : [];
    for (const use of uses) {
      const where = use.file ?? `${use.module}:${use.key}`;
      if (usesSeen.has(where)) fail(id, `${where} is listed by two assets`);
      usesSeen.add(where);
      if (!asset.contexts?.includes(use.context)) fail(id, `${where} is used in the ${use.context} context, which the asset's rights don't cover`);
      if (!SHA256.test(use.sha256 ?? "")) fail(id, `${where} needs the sha256 of the artwork as assessed`);
      if (!use.file && !(filled(use.module) && filled(use.key))) fail(id, "a use names a file or a module and key");
    }

    if (distribution?.status === "included") {
      if (!uses.length) fail(id, "an included asset is used somewhere; list its uses");
      if (!CLEARS.trademark.has(trademark?.status)) fail(id, `ships while its trade mark status is ${trademark?.status}`);
      if (!CLEARS.copyright.has(copyright?.status)) fail(id, `ships while its copyright status is ${copyright?.status}`);
      if (["denied", "revoked"].includes(permission?.state)) fail(id, `ships although permission was ${permission.state}`);
      if (NEED_PERMISSION.has(asset.kind) && permission?.state !== "granted") fail(id, `a ${asset.kind} ships only with its owner's permission on record`);
      if (["restricts", "restricts-unconfirmed"].includes(contract?.status) && permission?.state !== "granted")
        fail(id, "ships although terms that may bind the maintainer restrict it and no permission is on record");
    }
    if (distribution?.status === "excluded") {
      if (uses.length) fail(id, "an excluded asset must not be drawn anywhere");
      if (!filled(asset.source?.url) && !asset.restore)
        fail(id, "an excluded asset keeps a way back: its official source or the commit it can be restored from");
      if (asset.restore && !(filled(asset.restore.commit) && filled(asset.restore.file))) fail(id, "restore names a commit and a file");
      if (asset.restore && !(Array.isArray(asset.fingerprints) && asset.fingerprints.length && asset.fingerprints.every((f) => SHA256.test(f))))
        fail(id, "an asset that was drawn before keeps the sha256 of each of its paths, so it can't come back unnoticed");
    }
  }
  return problems;
}

/** The registry's file assets whose files differ from the artwork that was assessed. */
export function checkFiles(registry, base = root) {
  const problems = [];
  for (const asset of registry.assets)
    for (const use of asset.uses ?? []) {
      if (!use.file) continue;
      const path = join(base, use.file);
      if (!existsSync(path)) problems.push(`${asset.id}: ${use.file} is missing`);
      else if (sha256(readFileSync(path)) !== use.sha256)
        problems.push(`${asset.id}: ${use.file} changed since its rights were assessed (sha256 ${sha256(readFileSync(path))})`);
    }
  return problems;
}

/** Owners and licence notices that NOTICE.md must name for what ships. */
export function checkNotice(registry, notice) {
  const problems = [];
  for (const asset of registry.assets) {
    if (asset.distribution.status !== "included") continue;
    if (!notice.includes(asset.owner)) problems.push(`${asset.id}: NOTICE.md doesn't name ${asset.owner}`);
    if (asset.copyright.status === "open-license" && !notice.includes(asset.copyright.notice))
      problems.push(`${asset.id}: NOTICE.md lacks the notice "${asset.copyright.notice}" its ${asset.copyright.license} licence requires`);
  }
  return problems;
}

const PATH_STRING = /(?:d=["']|["'`])([Mm][0-9MmLlHhVvCcSsQqTtAaZz.,\-\s]{6,})["'`]/g;
const TEXT = new Set([
  ".ts",
  ".tsx",
  ".js",
  ".mjs",
  ".cjs",
  ".jsx",
  ".svg",
  ".html",
  ".css",
  ".json",
  ".md",
  ".mdx",
  ".astro",
  ".swift",
  ".rs",
  ".txt",
  ".yaml",
  ".yml",
]);

/** The SVG path strings in a text, as written. */
export const pathStrings = (text) => [...text.matchAll(PATH_STRING)].map((m) => m[1]);

/** Where an excluded asset's paths or a logo host appear in the given files. */
export function scan(registry, files, read = (file) => readFileSync(file, "utf8")) {
  const blocked = new Map();
  for (const asset of registry.assets)
    if (asset.distribution.status === "excluded") for (const fingerprint of asset.fingerprints ?? []) blocked.set(fingerprint, asset.id);
  const problems = [];
  for (const file of files) {
    if (!TEXT.has(extname(file))) continue;
    let text;
    try {
      text = read(file);
    } catch {
      continue;
    }
    for (const path of pathStrings(text)) {
      const asset = blocked.get(sha256(path));
      if (asset) problems.push(`${relative(root, file)}: draws ${asset}, which is excluded until its rights are cleared`);
    }
    for (const host of LOGO_HOSTS) if (text.includes(host)) problems.push(`${relative(root, file)}: loads logos from ${host}`);
  }
  return problems;
}

const tracked = () =>
  execFileSync("git", ["ls-files", "-z"], { cwd: root, encoding: "utf8" })
    .split("\0")
    .filter(Boolean)
    .map((file) => join(root, file));

const walk = (dir) =>
  existsSync(dir) && statSync(dir).isDirectory()
    ? readdirSync(dir, { recursive: true, withFileTypes: true })
        .filter((entry) => entry.isFile())
        .map((entry) => join(entry.parentPath, entry.name))
    : [];

// The registry and the pages that describe logo hosts and fingerprints name them on purpose.
const SCAN_SKIPS = new Set([REGISTRY, "scripts/brand-assets.mjs", "scripts/brand-assets.test.mjs", "BRAND_ASSETS.md", "NOTICE.md", "CHANGELOG.md"]);

// The builds that ship artwork: the UI library's package, the console's image, the apps and the sites.
export const BUILDS = [
  "packages/ui/dist",
  "apps/console/dist",
  "apps/showcase/dist",
  "apps/docs/dist",
  "apps/desktop-windows-linux/dist",
  "apps/mcp-views/dist",
];

export const loadRegistry = (base = root) => JSON.parse(readFileSync(join(base, REGISTRY), "utf8"));

function main() {
  const registry = loadRegistry();
  const files = [...tracked().filter((file) => !SCAN_SKIPS.has(relative(root, file))), ...BUILDS.flatMap((dir) => walk(join(root, dir)))];
  const problems = [
    ...validate(registry),
    ...checkFiles(registry),
    ...checkNotice(registry, readFileSync(join(root, "NOTICE.md"), "utf8")),
    ...scan(registry, files),
  ];
  for (const problem of problems) console.error(`brand assets: ${problem}`);
  if (problems.length) process.exit(1);
  const shipped = registry.assets.filter((asset) => asset.distribution.status === "included").length;
  const held = registry.assets.length - shipped;
  const built = BUILDS.filter((dir) => existsSync(join(root, dir)));
  console.log(
    `brand assets: ${shipped} cleared to ship and ${held} held back, none of the held ones in the source${built.length ? ` or in ${built.join(", ")}` : ""}`,
  );
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main();
