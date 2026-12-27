// Every mark of another company that Kaeso shows, and every one it doesn't: packages/ui/brand-assets.json decides, this file checks.
//
//   node scripts/brand-assets.mjs                    fails on anything the registry doesn't cover, in the source and in the builds
//   node scripts/brand-assets.mjs --write            writes what follows from the registry: the library's table and NOTICE.md's
//   node scripts/brand-assets.mjs --add <folder>     takes over a mark: its light and dark files and its source.json (BRAND_ASSETS.md)
//   node scripts/brand-assets.mjs --bring-back <folder>  the same for an owner Kaeso names in words
//   node scripts/brand-assets.mjs --take-out <mark>  takes out every mark of that mark's owner, given a mark's id or the owner's name
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, extname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const root = join(dirname(fileURLToPath(import.meta.url)), "..");
export const REGISTRY = "packages/ui/brand-assets.json";
export const TABLE = "packages/ui/src/components/kaeso/brands.ts";
export const KEYS = "packages/ui/src/components/kaeso/brand-keys.ts";
const FOLDER = "packages/ui";

/** What a mark stands for: a key's provider, a model's maker, a client Kaeso is added to, a source that reports to Kaeso. */
export const SHOWN_FOR = ["provider", "maker", "client", "source"];
export const PERMITTED = "With the owner's permission, beside its name.";
export const IDENTIFIES = "Identifies the owner's own service beside its name. Taken out when the owner asks.";
export const KINDS = ["deploy-button", "icon", "font", "recording", "kaeso-drawing"];
// The tiles a mark is drawn on, in px; `page` is the room an owner asks for on its own page.
const TILES = [16, 20, 28, 40];
// The smallest an icon that stands alone may be, in percent of a tile: a square one has the area of a round-cornered tile at about 95.
const LEAST = 92;

const SHA256 = /^[0-9a-f]{64}$/;
const DATE = /^\d{4}-\d{2}-\d{2}$/;
const ID = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const ADDRESS = /[^\s@/]+@[^\s@/]+\.[a-z]{2,}/i;
// The registry says what is shown and on what basis. Who was asked, who answered and which services anyone uses isn't in it.
const PRIVATE = /\b(maintainer|subscri\w+|contracts?|correspondence|replied|answered|declined|refused|denied|requested)\b/i;
const PICTURES = new Set([".svg", ".png", ".webp", ".jpg", ".jpeg"]);
const OTHER_PICTURES = new Set([".ico", ".gif", ".avif"]);
// Collections that redraw other companies' marks: a file from one of them is no owner's file, and the entry has to say so.
const REDRAWS = /simpleicons|simple-icons|lobehub|lobe-icons|models\.dev|wikimedia|wikipedia|worldvectorlogo|seeklogo|brandfetch/i;

// Hosts that serve other companies' logos. Kaeso ships the files it shows and never loads a logo from elsewhere.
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
const list = (value) => (Array.isArray(value) ? value : []);
const themes = (mark) => Object.entries(mark?.files ?? {});

// What a drawing needs. Anything else, a prefixed element included, could run, load something or ask for a font.
const DRAWS = new Set(
  (
    "svg g defs symbol use path rect circle ellipse line polyline polygon linearGradient radialGradient stop clipPath mask pattern image style title desc filter " +
    "feGaussianBlur feOffset feBlend feFlood feColorMatrix feComposite feMerge feMergeNode feDropShadow feMorphology feComponentTransfer feFuncR feFuncG feFuncB feFuncA"
  ).split(" "),
);

// The only addresses with "//" a drawing may hold: the two names of its own format, and a picture's base64 letters.
const NAMESPACE = /\sxmlns(?::\w+)?=(["'])http:\/\/www\.w3\.org\/(?:2000\/svg|1999\/xlink)\1/g;
const PICTURE = /href\s*=\s*(["'])data:image\/(?:png|jpeg|webp);base64,[A-Za-z0-9+/=\s]*\1/g;

// A CSS escape, or a character reference that can stand for a letter or sign of the code. One above 127 only writes a name.
const ESCAPED = /\\|&#(?!(?:12[89]|1[3-9]\d|[2-9]\d\d|[1-9]\d{3,});)/;

/** What in an SVG could run, load something or look different from the owner's file. Such a file is refused, never cleaned. */
export function unsafe(svg) {
  const found = new Set();
  if (/<!|<\?(?!xml )/.test(svg)) found.add("a comment, a document type, an entity or a processing instruction");
  if (ESCAPED.test(svg)) found.add("an escaped character, which can hide a script or an address");
  for (const [, name] of svg.matchAll(/<(?![/?!])([^\s/>]*)/g))
    if (!DRAWS.has(name)) found.add(name === "text" ? "live text, which needs a font" : `<${name}>, which no drawing needs`);
  if (/(?<![\w-])on[a-z]+\s*=|javascript:/i.test(svg)) found.add("a script");
  const addresses = svg.replace(NAMESPACE, " ").replace(PICTURE, " ");
  if (/(?:href|src)\s*=\s*(?!["']#)|url\(\s*["']?(?!#)|@import|image-set|\/\//i.test(addresses)) found.add("an outside reference");
  if (/prefers-|light-dark|@media/i.test(svg)) found.add("a rule that follows the computer and not Kaeso's own light and dark");
  // A picture without a viewBox scales by its own width and height.
  if (!/viewBox=|<svg[^>]*\swidth="[\d.]+(px)?"[^>]*\sheight="[\d.]+(px)?"/.test(svg)) found.add("neither a viewBox nor a width and height");
  return [...found];
}

const LEGAL_FORMS = /\b(inc|llc|ltd|limited|gmbh|corp|corporation|co|company|sas|pte|ag)\b/g;
/** An owner's name without its legal form and punctuation, so "Example, Inc." is Example. */
const plain = (name = "") =>
  name
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .replace(LEGAL_FORMS, " ")
    .replace(/ +/g, " ")
    .trim();

/** Every problem with the registry's own data, each as a sentence that names the entry. */
export function validate(registry) {
  const problems = [];
  const fail = (id, message) => problems.push(`${id}: ${message}`);
  if (registry?.version !== 2) problems.push("registry: version must be 2");
  if (!DATE.test(registry?.reviewed ?? "")) problems.push("registry: reviewed must be a date");
  if (!list(registry?.marks).length) problems.push("registry: no marks");
  const ids = new Set();
  const identify = (id) => {
    if (!ID.test(id ?? "")) fail(id ?? "(no id)", "id must be lowercase words joined by hyphens");
    if (ids.has(id)) fail(id, "id is used twice");
    ids.add(id);
  };
  const keys = new Map();
  const shownFor = (entry) => {
    const kinds = Object.entries(entry.shownFor ?? {});
    if (!kinds.length) fail(entry.id, "shownFor names nothing the mark is shown for");
    for (const [kind, names] of kinds) {
      if (!SHOWN_FOR.includes(kind) || !list(names).length) fail(entry.id, `shownFor.${kind} must be one of ${SHOWN_FOR.join(", ")} with its keys`);
      for (const name of list(names)) {
        const key = `${kind} ${name}`;
        if (keys.has(key)) fail(entry.id, `${key} is already ${keys.get(key)}'s`);
        keys.set(key, entry.id);
      }
    }
  };

  const named = new Set(list(registry?.named).map((entry) => plain(entry.owner)));
  for (const mark of list(registry?.marks)) {
    const { id } = mark;
    identify(id);
    shownFor(mark);
    for (const field of ["owner", "product", "rightsHolder"]) if (!filled(mark[field])) fail(id, `${field} is missing`);
    if (named.has(plain(mark.owner)) || named.has(plain(mark.rightsHolder))) fail(id, `Kaeso names ${mark.owner} in words, so it shows none of its marks`);
    if (![PERMITTED, IDENTIFIES].includes(mark.basis)) fail(id, `basis must be "${PERMITTED}" or "${IDENTIFIES}"`);
    if ((mark.basis === PERMITTED) !== DATE.test(mark.permitted ?? ""))
      fail(id, "a mark with its owner's permission has its date in permitted, and only such a mark");
    if (!mark.files?.light) fail(id, "files.light is missing");
    for (const [theme, file] of themes(mark)) {
      if (!["light", "dark", "small"].includes(theme)) fail(id, `files.${theme} is neither light, dark nor small`);
      if (theme === "small" && !mark.minimum) fail(id, "files.small is for a mark whose owner asks for a minimum size");
      if (!PICTURES.has(extname(file.file ?? "")) || file.file !== `brands/${id}/${theme}${extname(file.file)}`)
        fail(id, `files.${theme}.file must be brands/${id}/${theme}.svg, .png, .webp or .jpg`);
      if (!SHA256.test(file.sha256 ?? "") || !SHA256.test(file.from?.sha256 ?? ""))
        fail(id, `files.${theme} needs the sha256 of the owner's file and of the one that ships`);
      if (!/^https:\/\//.test(file.from?.url ?? "")) fail(id, `files.${theme}.from.url must be the address the owner publishes the file at`);
      if (
        (theme === "small" || mark.alone ? file.size !== undefined || (theme !== "small" && mark.fit === "mark") : mark.fit === "mark") &&
        !(list(file.size).length >= 2 && file.size.every(Number.isFinite))
      )
        fail(id, `files.${theme}.size must be its width and height in percent of the tile`);
      if (file.behind !== undefined && !(mark.fit === "tile" && theme !== "small" && /^#[0-9a-f]{6}$/.test(file.behind)))
        fail(id, `files.${theme}.behind is the background color of an app icon that fills the tile, as #rrggbb`);
      if (!DATE.test(file.from?.retrieved ?? "")) fail(id, `files.${theme}.from.retrieved must be a date`);
      if (REDRAWS.test(file.from?.url ?? "") && !filled(file.from?.redraw))
        fail(id, `files.${theme} comes from a collection that redraws marks: name it in from.redraw`);
    }
    if (!["mark", "tile"].includes(mark.fit)) fail(id, "fit must be mark or tile");
    for (const field of ["asIs", "alone"]) if (mark[field] !== undefined && mark[field] !== true) fail(id, `${field} is true or left out`);
    if (mark.asIs) {
      if (mark.fit === "tile" && !mark.alone)
        fail(id, "its owner forbids changes, so an icon with its own background stands alone: a tile would cut its corners");
      if (themes(mark).some(([, file]) => file.behind)) fail(id, "its owner forbids changes, so no color of Kaeso's goes behind it");
      if (!list(mark.conditions).length) fail(id, "asIs needs the owner's sentence in conditions");
    }
    if (mark.alone && (!mark.asIs || mark.ground)) fail(id, "a mark that stands alone is one its owner forbids changes to (asIs), on no ground of Kaeso's");
    if (
      mark.fit === "tile" &&
      themes(mark).some(([theme, { size }]) => theme !== "small" && size && !(mark.alone && size[0] === size[1] && size[0] >= LEAST && size[0] < 100))
    )
      fail(id, `an icon with its own background has a size only where it stands alone, up to ${100 - LEAST} % smaller than a tile`);
    if (mark.ground !== undefined && (!["light", "dark"].includes(mark.ground) || mark.files?.dark))
      fail(id, "ground is light or dark, for a mark with one version only");
    if (!Array.isArray(mark.conditions)) fail(id, "conditions must list the owner's published conditions word for word, or be empty");
    if (mark.terms !== undefined && !(/^https:\/\//.test(mark.terms.url ?? "") && filled(mark.terms.clause)))
      fail(id, "terms needs the clause and its address");
    if (mark.licence !== undefined && !(filled(mark.licence.id) && filled(mark.licence.notice)))
      fail(id, "licence needs its SPDX identifier and the notice it requires");
    for (const field of ["product", "note"])
      if (PRIVATE.test(mark[field] ?? "")) fail(id, `${field} says something private: the registry holds facts about the mark only`);
    if (ADDRESS.test(JSON.stringify(mark))) fail(id, "an entry names no one's email address");
  }
  for (const entry of list(registry?.named)) {
    identify(entry.id);
    shownFor(entry);
    for (const field of ["owner", "product"]) if (!filled(entry[field])) fail(entry.id, `${field} is missing`);
    const extra = Object.keys(entry).filter((field) => !["id", "owner", "product", "shownFor", "fingerprints"].includes(field));
    if (extra.length) fail(entry.id, `an owner named in words has no ${extra.join(", ")}: every one reads the same`);
  }
  for (const entry of [...list(registry?.named), ...list(registry?.retired)])
    if (!Array.isArray(entry.fingerprints) || entry.fingerprints.some((print) => !SHA256.test(print))) fail(entry.id, "fingerprints must be sha256 hashes");
  for (const entry of list(registry?.retired)) {
    identify(entry.id);
    if (!filled(entry.owner) || !filled(entry.why) || !entry.fingerprints?.length)
      fail(entry.id, "a retired drawing names its owner, why it doesn't come back, and its fingerprints");
  }
  for (const asset of list(registry?.assets)) {
    identify(asset.id);
    if (!KINDS.includes(asset.kind)) fail(asset.id, `kind ${asset.kind} is unknown`);
    for (const field of ["owner", "source", "basis"]) if (!filled(asset[field])) fail(asset.id, `${field} is missing`);
    if (!list(asset.files).length && !filled(asset.drawing)) fail(asset.id, "an asset names its files or its drawing");
    for (const file of list(asset.files)) if (!filled(file.file) || !SHA256.test(file.sha256 ?? "")) fail(asset.id, "each file needs its path and its sha256");
  }
  return problems;
}

/** The files the registry lists that are missing or changed, those it doesn't list, and what an SVG must not hold. */
export function checkFiles(registry, base = root) {
  const problems = [];
  const same = (id, file, sha) => {
    const path = join(base, file);
    if (!existsSync(path)) return void problems.push(`${id}: ${file} is missing`);
    const found = sha256(readFileSync(path));
    if (found !== sha) problems.push(`${id}: ${file} isn't the file on record (sha256 ${found})`);
  };
  const listed = new Set();
  for (const mark of registry.marks)
    for (const [, file] of themes(mark)) {
      const path = `${FOLDER}/${file.file}`;
      listed.add(path);
      same(mark.id, path, file.sha256);
      if (extname(path) === ".svg" && existsSync(join(base, path)))
        for (const thing of unsafe(readFileSync(join(base, path), "utf8"))) problems.push(`${mark.id}: ${path} holds ${thing}`);
    }
  for (const asset of registry.assets) for (const file of list(asset.files)) same(asset.id, file.file, file.sha256);
  for (const path of walk(join(base, FOLDER, "brands"))) {
    const file = relative(base, path);
    if (!listed.has(file)) problems.push(`${file}: no entry in ${REGISTRY} covers it`);
  }
  return problems;
}

const PATH_STRING = /(?:d=\\?["']|["'`])([Mm][0-9MmLlHhVvCcSsQqTtAaZz.,\-\s]{6,})\\?["'`]/g;
const IMAGE = "data:image\\/(?:svg\\+xml|png|webp|jpe?g)";
const DATA_ADDRESSES = [
  new RegExp(`(["'\`])${IMAGE}([^,"'\`]*),((?:(?!\\1)[^\\\\\\n]|\\\\.)*)\\1`, "g"),
  new RegExp(`(url\\()${IMAGE}([^,)]*),([^)]+)\\)`, "g"),
];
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
  ".map",
]);

/** The SVG path strings in a text, as written. */
export const pathStrings = (text) => [...text.matchAll(PATH_STRING)].map((m) => m[1]);

// A frame or a backdrop is a path too, and the same one in many drawings.
const DISTINCT = 40;

/** What a picture is recognised by: its own hash and, in an SVG, each path's that is long enough to be only this drawing's. */
export function fingerprintsOf(data, extension) {
  const paths = extension === ".svg" ? pathStrings(data.toString("utf8")).filter((path) => path.length >= DISTINCT) : [];
  return [...new Set([sha256(data), ...paths.map(sha256)])];
}

function embedded(text) {
  const found = [];
  for (const [, , parameters, body] of DATA_ADDRESSES.flatMap((address) => [...text.matchAll(address)])) {
    try {
      found.push(/;base64/i.test(parameters) ? Buffer.from(body, "base64") : Buffer.from(decodeURIComponent(body)));
    } catch {
      // An address cut off by a template isn't a picture yet.
    }
  }
  return found;
}

/** Where a drawing Kaeso doesn't show, or a logo host, appears in the given files: as code, as a picture or inside a data address. */
export function scan(registry, files, read = readFileSync) {
  const blocked = new Map();
  for (const entry of [...list(registry.named), ...list(registry.retired)]) for (const print of entry.fingerprints) blocked.set(print, entry.id);
  const problems = new Set();
  for (const file of files) {
    const extension = extname(file);
    if (!TEXT.has(extension) && !PICTURES.has(extension) && !OTHER_PICTURES.has(extension)) continue;
    let data;
    try {
      data = Buffer.from(read(file));
    } catch {
      continue;
    }
    const where = relative(root, file);
    const seen = (print) => blocked.has(print) && problems.add(`${where}: draws ${blocked.get(print)}, which Kaeso doesn't show`);
    seen(sha256(data));
    if (!TEXT.has(extension)) continue;
    const text = data.toString("utf8");
    for (const path of pathStrings(text)) seen(sha256(path));
    for (const picture of embedded(text)) {
      seen(sha256(picture));
      for (const path of pathStrings(picture.toString("utf8"))) seen(sha256(path));
    }
    for (const host of LOGO_HOSTS) if (text.includes(host)) problems.add(`${where}: loads logos from ${host}`);
  }
  return [...problems];
}

const byName = (a, b) => a.localeCompare(b, "en", { sensitivity: "base" });

/**
 * How large a file stands on a tile, in percent of it, and how far it moves so that its drawing is in the middle. Every mark
 * gets the same area rather than the same height; a thin drawing a little more, a solid one a little less, none near the edge.
 */
export function sizeOf({ width, height, ratio, ink, x = 0, y = 0 }, minimum = {}) {
  const weight = Math.min(1.08, Math.max(0.94, (0.6 / ink) ** 0.15));
  let [w, h] = [68 * weight * Math.sqrt(ratio), (68 * weight) / Math.sqrt(ratio)];
  const most = 80 / Math.max(w, h);
  const asked = Math.max((minimum?.width ?? 0) / w, (minimum?.height ?? 0) / h) / (TILES.at(-1) / 100);
  const grow = Math.min(most, asked > 1 && asked <= most ? asked : 1);
  const size = [(w * grow) / width, (h * grow) / height];
  const move = [-x * size[0], -y * size[1]];
  const round = (n) => Math.round(n * 10) / 10 || 0;
  return (Math.max(...move.map(Math.abs)) < 1 ? size : [...size, ...move]).map(round);
}

// The smallest tile on which a mark keeps the size its owner asks for; 0 when no tile has the room.
function smallestTile({ files, minimum, room }) {
  if (room) return 0;
  if (!minimum || !files.light.size) return undefined;
  const [width, height] = files.light.size.slice(0, 2).map((side, i) => side * (files.light.drawn?.[i] ?? 1));
  const fits = TILES.find((tile) => (tile * width) / 100 >= (minimum.width ?? 0) && (tile * height) / 100 >= (minimum.height ?? 0));
  return fits === TILES[0] ? undefined : (fits ?? 0);
}

const quote = (key) => (/^[a-z]\w*$/.test(key) ? key : JSON.stringify(key));

/** The library's table of marks, which loads by need, and the keys a tile knows beforehand. */
export function tables(registry) {
  const marks = [...registry.marks].sort((a, b) => byName(a.id, b.id));
  const address = (file) => `new URL("../../../${file.file}", import.meta.url).href`;
  const rows = marks.map((mark) => {
    const from = smallestTile(mark);
    const fields = [
      `image: ${address(mark.files.light)}`,
      mark.files.dark && `dark: ${address(mark.files.dark)}`,
      mark.fit === "tile" && !mark.files.light.size ? "fill: true" : `size: [${mark.files.light.size.join(", ")}]`,
      mark.alone && "alone: true",
      mark.files.light.behind && `behind: "${mark.files.light.behind}"`,
      mark.files.dark?.behind && `darkBehind: "${mark.files.dark.behind}"`,
      mark.files.dark?.size && String(mark.files.dark.size) !== String(mark.files.light.size) && `darkSize: [${mark.files.dark.size.join(", ")}]`,
      mark.ground && `on: "${mark.ground}"`,
      from !== undefined && `from: ${from}`,
      from !== undefined &&
        mark.files.small &&
        `small: { image: ${address(mark.files.small)}, ${mark.files.small.size ? `size: [${mark.files.small.size.join(", ")}]` : "fill: true"} }`,
      mark.room &&
        `room: ${JSON.stringify(mark.room)
          .replace(/"(\w+)":/g, " $1: ")
          .replace(/\}/g, " }")}`,
    ].filter(Boolean);
    return `    ${quote(mark.id)}: { ${fields.join(", ")} },`;
  });
  const byKind = SHOWN_FOR.map((kind) => [
    kind,
    marks.flatMap((mark) => list(mark.shownFor[kind]).map((key) => [key, mark.id])).sort(([a], [b]) => byName(a, b)),
  ]);
  const head = "// Written by `node scripts/brand-assets.mjs --write` from brand-assets.json; change the registry, not this file.\n";
  return {
    [TABLE]: `${head}// Each mark is its owner's, shown to identify the owner's own service, and not under Kaeso's MIT License; see NOTICE.md.
import type { BrandKind, BrandMark } from "./brand-mark.js";

/** Every mark Kaeso shows, by what it stands for. The pictures load as each is drawn. */
export function brandMarks(): Record<BrandKind, Readonly<Record<string, BrandMark>>> {
  const marks = {
${rows.join("\n")}
  } satisfies Record<string, BrandMark>;
  return {
${byKind.map(([kind, keys]) => `    ${kind}: { ${keys.map(([key, id]) => `${quote(key)}: marks${/^[a-z]\w*$/.test(id) ? `.${id}` : `[${JSON.stringify(id)}]`}`).join(", ")} },`).join("\n")}
  };
}
`,
    [KEYS]: `${head}import type { BrandKind } from "./brand-mark.js";

/** The keys that have a mark, between spaces, so a tile knows whether to wait for one without loading the table. */
export const BRAND_KEYS: Readonly<Record<BrandKind, string>> = {
${byKind.map(([kind, keys]) => `  ${kind}: "${["", ...keys.map(([key]) => key), ""].join(" ").replace(/^ +$/, " ")}",`).join("\n")}
};

/** The tile an owner asks for on a page of its own, which stands before its mark has loaded. */
export const BRAND_ROOMS: Readonly<Record<string, { width: number; height: number }>> = {
${marks
  .filter((mark) => mark.room)
  .flatMap((mark) =>
    SHOWN_FOR.flatMap((kind) =>
      list(mark.shownFor[kind]).map((key) => `  "${kind} ${key}": { width: ${mark.room.tile.width}, height: ${mark.room.tile.height} },`),
    ),
  )
  .join("\n")}
};
`,
  };
}

const KIND_WORDS = { provider: "provider", maker: "models", client: "client", source: "source" };
const cell = (text) => text.replaceAll("|", "\\|");

/** NOTICE.md's table of the marks Kaeso shows: one line for each owner. */
export function noticeTable(registry) {
  const owners = Map.groupBy(
    [...registry.marks].sort((a, b) => byName(a.owner, b.owner) || byName(a.id, b.id)),
    (mark) => mark.owner,
  );
  const lines = [...owners].map(([owner, marks]) => {
    const kinds = SHOWN_FOR.filter((kind) => marks.some((mark) => mark.shownFor[kind])).map((kind) => KIND_WORDS[kind]);
    const pages = new Map(
      marks.map((mark) => mark.files.light.from).map((from) => [from.page ?? from.url, new URL(from.page ?? from.url).hostname.replace(/^www\./, "")]),
    );
    const conditions = [
      marks.some((mark) => mark.permitted) && "with the owner's permission",
      ...new Map(marks.filter((mark) => mark.guidelines).map((mark) => [mark.guidelines, `[the owner's guidelines](${mark.guidelines})`])).values(),
      ...new Set(marks.filter((mark) => mark.licence).map((mark) => mark.licence.id)),
    ].filter(Boolean);
    return [
      owner,
      [...new Set(marks.map((mark) => mark.product))].join(", ") + ` (${kinds.join(", ")})`,
      [...pages].map(([url, host]) => `[${host}](${url})`).join(", "),
      conditions.join("; "),
    ].map(cell);
  });
  return `| Owner | Shown for | File from | Conditions |\n| --- | --- | --- | --- |\n${lines.map((line) => `| ${line.join(" | ")} |`).join("\n")}`;
}

/** What stands under the table: the licences some files are under, with their notices, and the lines owners ask for beside their marks. */
export function underTable(registry) {
  const marks = [...registry.marks].sort((a, b) => byName(a.product, b.product));
  const licences = marks
    .filter((mark) => mark.licence)
    .map(({ product, licence }) => `- ${product}: [${licence.id}](https://spdx.org/licenses/${licence.id}.html), ${licence.notice}`);
  const lines = [...new Set(marks.filter((mark) => mark.attribution).map((mark) => mark.attribution))].sort(byName).map((line) => `- ${line}`);
  return [
    licences.length && `Some of these files are under a licence of their own, which covers the drawing and not the trademark:\n\n${licences.join("\n")}`,
    lines.length && `Some marks come with a line of their own:\n\n${lines.join("\n")}`,
  ]
    .filter(Boolean)
    .map((part) => `\n\n${part}`)
    .join("");
}

const NOTICES = {
  "NOTICE.md": (registry) => noticeTable(registry) + underTable(registry),
  "packages/ui/NOTICE.md": (registry) => underTable(registry).trim(),
};
const WRITTEN_PART = /(<!-- marks: written by scripts\/brand-assets\.mjs --write -->\n)[\s\S]*?(\n<!-- \/marks -->)/;

export function withMarks(file, notice, registry) {
  if (!WRITTEN_PART.test(notice)) throw new Error(`${file} has no place for the marks`);
  return notice.replace(WRITTEN_PART, (_, start, end) => `${start}\n${NOTICES[file](registry)}\n${end}`);
}

const squeeze = (text) =>
  text
    .replace(/ +\|/g, " |")
    .replace(/\| -+/g, "| -")
    .replace(/\s+/g, " ")
    .replace(/, ([}\]])/g, " $1")
    .replace(/ ?([[\](){}]) ?/g, "$1");

/** What the registry says and the generated files and notices don't. A formatter may lay both out as it likes. */
export function checkWritten(registry, read = (file) => readFileSync(join(root, file), "utf8")) {
  const problems = [];
  const stale = (file, wanted) =>
    squeeze(read(file)) === squeeze(wanted) || problems.push(`${file}: differs from the registry; run node scripts/brand-assets.mjs --write`);
  for (const [file, text] of Object.entries(tables(registry))) stale(file, text);
  for (const file of Object.keys(NOTICES)) stale(file, withMarks(file, read(file), registry));
  const notice = read("NOTICE.md");
  for (const { id, licence } of [...registry.marks, ...registry.assets])
    if (licence && !notice.includes(licence.notice)) problems.push(`${id}: NOTICE.md lacks the notice "${licence.notice}" its licence ${licence.id} requires`);
  return problems;
}

// The library names each file it ships `<mark>.<hash>`, and an app's bundler keeps that name.
const SHIPPED_NAME = /^[a-z0-9-]+\.[0-9a-f]{8}[-.]/;

/** The marks' files in a build that no entry covers. */
export function checkBuilt(registry, files, read = readFileSync) {
  const known = new Set(registry.marks.flatMap((mark) => themes(mark).map(([, file]) => file.sha256)));
  return files
    .filter(
      (file) => PICTURES.has(extname(file)) && (basename(dirname(file)) === "brands" || SHIPPED_NAME.test(basename(file))) && !known.has(sha256(read(file))),
    )
    .map((file) => `${relative(root, file)}: no entry in ${REGISTRY} covers it`);
}

const tracked = () =>
  execFileSync("git", ["ls-files", "-z"], { cwd: root, encoding: "utf8" })
    .split("\0")
    .filter(Boolean)
    .map((file) => join(root, file));

function walk(dir) {
  return existsSync(dir) && statSync(dir).isDirectory()
    ? readdirSync(dir, { recursive: true, withFileTypes: true })
        .filter((entry) => !entry.isDirectory())
        .map((entry) => join(entry.parentPath, entry.name))
    : [];
}

// The registry and the pages that describe logo hosts and fingerprints name them on purpose.
export const SCAN_SKIPS = new Set([REGISTRY, "scripts/brand-assets.mjs", "scripts/brand-assets.test.mjs", "BRAND_ASSETS.md", "NOTICE.md", "CHANGELOG.md"]);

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
const saveRegistry = (registry) => writeFileSync(join(root, REGISTRY), `${JSON.stringify(registry, null, 2)}\n`);

function write(registry) {
  for (const [file, text] of Object.entries(tables(registry))) writeFileSync(join(root, file), text);
  for (const file of Object.keys(NOTICES)) writeFileSync(join(root, file), withMarks(file, readFileSync(join(root, file), "utf8"), registry));
  execFileSync("pnpm", ["exec", "prettier", "--write", TABLE, KEYS, ...Object.values(DRAWINGS), ...Object.keys(NOTICES), REGISTRY], {
    cwd: root,
    stdio: "ignore",
  });
}

const tidy = (object) => Object.fromEntries(Object.entries(object).filter(([, value]) => value !== undefined && value !== null));

/** The registry's entry for a folder with a mark's files and its source.json. */
export function entryOf(id, source) {
  const minimum = typeof source.minimum === "number" ? { height: source.minimum } : source.minimum;
  const kinds = Object.entries(source.shownFor ?? {}).filter(([kind, keys]) => SHOWN_FOR.includes(kind) && list(keys).length);
  const files = Object.entries(source.files).map(([theme, file]) => [
    theme,
    {
      file: `brands/${id}/${theme}${extname(file.name)}`,
      sha256: file.shipped,
      ...((theme === "small" ? file.fit : source.fit) === "mark" ? { size: sizeOf(file.drawn, theme === "small" ? undefined : minimum) } : {}),
      ...(theme !== "small" && source.fit === "tile" && source.size ? { size: [source.size, source.size] } : {}),
      // An owner's smallest size is the drawing's, not that of the empty canvas around it.
      ...(theme === "light" && source.fit === "mark" && minimum && (file.drawn.width < 1 || file.drawn.height < 1)
        ? { drawn: [file.drawn.width, file.drawn.height] }
        : {}),
      ...(file.behind ? { behind: file.behind } : {}),
      from: tidy({ url: file.url, page: file.page, retrieved: file.retrieved, sha256: file.sha256, redraw: file.redraw }),
    },
  ]);
  return tidy({
    id,
    owner: source.owner,
    rightsHolder: source.rightsHolder,
    product: source.product,
    shownFor: Object.fromEntries(kinds),
    files: Object.fromEntries(files),
    fit: source.fit,
    asIs: source.asIs,
    alone: source.alone,
    ground: source.ground,
    minimum,
    room: source.room,
    basis: source.permitted ? PERMITTED : IDENTIFIES,
    permitted: source.permitted,
    guidelines: source.guidelines,
    conditions: source.conditions ?? [],
    terms: source.terms,
    licence: source.licence,
    attribution: source.attribution,
  });
}

/** The registry with a folder's mark in it. An owner named in words has to be brought back on purpose. */
export function add(registry, folder, back) {
  const id = basename(folder);
  if (!ID.test(id)) throw new Error(`${folder}: a mark's folder has a name of lowercase words joined by hyphens`);
  if (!relative(join(root, FOLDER, "brands"), folder).startsWith("..")) throw new Error(`${folder} is what ships; name the folder the mark comes from`);
  const source = JSON.parse(readFileSync(join(folder, "source.json"), "utf8"));
  const isNamed = (entry) => plain(entry.owner) === plain(source.owner);
  if (!back && registry.named.some(isNamed)) throw new Error(`Kaeso names ${source.owner} in words; --bring-back takes its mark over all the same`);
  for (const [theme, file] of Object.entries(source.files)) {
    file.name = readdirSync(folder).find((entry) => basename(entry, extname(entry)) === theme && PICTURES.has(extname(entry)));
    if (!file.name) throw new Error(`${folder} has no ${theme}.svg, .png, .webp or .jpg`);
  }
  const entry = entryOf(id, source);
  const covers = (other) => Object.entries(other.shownFor).every(([kind, keys]) => keys.every((key) => list(entry.shownFor[kind]).includes(key)));
  return {
    ...registry,
    named: registry.named.filter((other) => !(isNamed(other) && covers(other))),
    marks: [...registry.marks.filter((mark) => mark.id !== id), entry].sort((a, b) => byName(a.id, b.id)),
  };
}

function copy(folder) {
  const to = join(root, FOLDER, "brands", basename(folder));
  rmSync(to, { recursive: true, force: true });
  mkdirSync(to, { recursive: true });
  for (const file of readdirSync(folder))
    if (["light", "dark", "small"].includes(basename(file, extname(file))) && PICTURES.has(extname(file))) copyFileSync(join(folder, file), join(to, file));
}

// Drawings of owners' marks that the library's public API still holds until its next minor release, by what they stand for.
export const DRAWINGS = { provider: "packages/ui/src/components/kaeso/provider-marks.ts", source: "packages/ui/src/components/kaeso/source-marks.ts" };
/** What stands in the place of a drawing that is taken out: a plain square, so an app that reads the entry still works. */
export const PLAIN = "M5 5h14v14H5z";

/** A drawing's entry in the text of one of those files. */
function entryIn(text, key) {
  const start = new RegExp(`^  (?:${key}|"${key}"):`, "m").exec(text)?.index;
  if (start === undefined) return undefined;
  const next = text.slice(start + 3).search(/^(?: {2}[\w"]|\};)/m);
  return text.slice(start, start + 3 + next);
}

/** Takes out every mark of an owner: the files and drawings go, their fingerprints stay, and the owner's name stands in words. */
export function takeOut(registry, which, read = (file) => readFileSync(join(root, file))) {
  const wanted = plain(which);
  const owner = registry.marks.find((mark) => mark.id === which.toLowerCase() || plain(mark.owner) === wanted)?.owner;
  if (!owner) throw new Error(`Kaeso shows no mark called ${which}`);
  const taken = registry.marks.filter((mark) => mark.owner === owner);
  const drawings = {};
  const entries = taken.map(({ id, product, shownFor, files }) => {
    const prints = themes({ files }).flatMap(([, { file }]) => fingerprintsOf(read(`${FOLDER}/${file}`), extname(file)));
    for (const [kind, file] of Object.entries(DRAWINGS))
      for (const key of list(shownFor[kind])) {
        const text = drawings[file] ?? String(read(file));
        const entry = entryIn(text, key);
        if (!entry) continue;
        prints.push(
          ...pathStrings(entry)
            .filter((path) => path !== PLAIN)
            .map(sha256),
        );
        drawings[file] = text.replace(entry, () => entry.replace(PATH_STRING, (whole, path) => whole.replace(path, () => PLAIN)));
      }
    return { id, owner, product, shownFor, fingerprints: [...new Set(prints)] };
  });
  return {
    registry: {
      ...registry,
      marks: registry.marks.filter((mark) => mark.owner !== owner),
      named: [...registry.named, ...entries].sort((a, b) => byName(a.id, b.id)),
    },
    taken,
    drawings,
  };
}

/** Changes the registry and what follows from it, or nothing at all when the result isn't valid. */
function change(command, args) {
  let registry = loadRegistry();
  const files = [];
  if (["--add", "--bring-back"].includes(command))
    for (const folder of args.map((path) => resolve(path))) {
      registry = add(registry, folder, command === "--bring-back");
      files.push(() => copy(folder));
    }
  if (command === "--take-out") {
    const drawn = {};
    for (const which of args) {
      const out = takeOut(registry, which, (file) => drawn[file] ?? readFileSync(join(root, file)));
      registry = out.registry;
      Object.assign(drawn, out.drawings);
      for (const mark of out.taken) files.push(() => rmSync(join(root, FOLDER, "brands", mark.id), { recursive: true, force: true }));
      console.log(`${out.taken[0].owner}: ${out.taken.map((mark) => mark.id).join(", ")} taken out; Kaeso names it in words`);
    }
    for (const [file, text] of Object.entries(drawn)) files.push(() => writeFileSync(join(root, file), text));
  }
  const problems = validate(registry);
  if (problems.length) throw new Error(`nothing changed:\n${problems.join("\n")}`);
  for (const step of files) step();
  if (args.length) saveRegistry(registry);
  write(registry);
}

/** The builds that are there. After a change they are from before it, so they say nothing about it until they are made again. */
export const builds = (command, base = root) => (command ? [] : BUILDS.filter((dir) => existsSync(join(base, dir))));

function main([command, ...args]) {
  if (command) change(command, args);
  const registry = loadRegistry();
  const checked = builds(command);
  const built = checked.flatMap((dir) => walk(join(root, dir)));
  const problems = [
    ...validate(registry),
    ...checkFiles(registry),
    ...checkWritten(registry),
    ...scan(registry, [...tracked().filter((file) => !SCAN_SKIPS.has(relative(root, file))), ...built]),
    ...checkBuilt(registry, built),
  ];
  for (const problem of problems) console.error(`brand assets: ${problem}`);
  if (problems.length) process.exit(1);
  const owners = new Set(registry.marks.map((mark) => mark.owner)).size;
  console.log(
    `brand assets: ${registry.marks.length} marks of ${owners} owners, each its file on record; none that Kaeso doesn't show in the source${checked.length ? ` or in ${checked.join(", ")}` : ""}`,
  );
  const before = command ? builds() : [];
  if (before.length) console.log(`brand assets: ${before.join(", ")} ${before.length === 1 ? "is" : "are"} from before this change; build again`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv.slice(2));
