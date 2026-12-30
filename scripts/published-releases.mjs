// Which releases people could install. A tag alone isn't one: a release can be withdrawn after its tag, and then GitHub
// has no release for it, only a draft, or one marked as a pre-release although its version isn't one.
//
//   node scripts/published-releases.mjs previous <version> <owner/repository>
//     as JSON, the newest release before <version> that published a release.json, and the tags after it that say installs
//     update to them by hand
//   node scripts/published-releases.mjs before <version> <owner/repository> <count>
//     the newest <count> releases before <version> that published a release.json, newest first, comma-separated
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

export const MANIFEST = "release.json";
/** The line the Release workflow adds to a tag's message when it was started with `manual`: a withdrawn release has no release.json that says it. */
export const BY_HAND = "Installs update to it by hand.";

export const versionTags = (git, ...filters) =>
  git(["-c", "versionsort.suffix=-", "tag", "--list", "v*", "--sort=-v:refname", ...filters])
    .split("\n")
    .map((tag) => tag.trim())
    .filter(Boolean);

/** Every release GitHub shows to everyone, by its tag, with the names of its files. */
export function publishedReleases({ repository, gh }) {
  const query = ".[] | select(.draft | not) | {tag: .tag_name, prerelease, assets: [.assets[].name]}";
  const releases = gh(["api", "--paginate", `repos/${repository}/releases?per_page=100`, "--jq", query])
    .split("\n")
    .filter((line) => line.trim())
    .map((line) => JSON.parse(line));
  return new Map(releases.map(({ tag, ...release }) => [tag, release]));
}

/** The newest tag that was released, and the versions tagged after it that never were, newest first. */
export function sincePublished(tags, published) {
  const released = (tag) => published.has(tag) && (tag.includes("-") || !published.get(tag).prerelease);
  const at = tags.findIndex(released);
  // Taking every tag for withdrawn would fold the whole changelog into one release.
  if (tags.length && at === -1) throw new Error(`GitHub shows no release for any of ${tags.length} tags, so what the last one was can't be told`);
  return { since: tags[at] ?? null, withdrawn: tags.slice(0, Math.max(0, at)).map((tag) => tag.slice(1)) };
}

/** What release.json is written against: steps by hand since then still count, those of a withdrawn release too. */
export function previousManifest({ version, repository, git, gh }) {
  const tags = versionTags(git, "--merged", "HEAD").filter((tag) => tag !== `v${version}`);
  if (!tags.length) return { previous: null, by_hand: [] };
  const published = publishedReleases({ repository, gh });
  const at = tags.findIndex((tag) => published.get(tag)?.assets.includes(MANIFEST));
  if (at === -1) throw new Error(`no release before ${version} has a ${MANIFEST}, so the steps by hand it names can't carry over`);
  const by_hand = tags.slice(0, at).filter((tag) => git(["tag", "--list", "--format=%(contents)", tag]).split("\n").includes(BY_HAND));
  return { previous: tags[at], by_hand };
}

/** The newest versions before one that people could install, newest first. */
export function versionsBefore({ version, repository, count, git, gh }) {
  const tags = versionTags(git, "--merged", "HEAD").filter((tag) => tag !== `v${version}`);
  const published = publishedReleases({ repository, gh });
  const releases = tags.filter((tag) => published.get(tag)?.assets.includes(MANIFEST));
  return releases.slice(0, count).map((tag) => tag.slice(1));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [command, version, repository, count] = process.argv.slice(2);
  if (!["previous", "before"].includes(command) || !version || !repository || (command === "before" && !(Number(count) > 0))) {
    console.error("usage: node scripts/published-releases.mjs previous <version> <owner/repository>");
    console.error("       node scripts/published-releases.mjs before <version> <owner/repository> <count>");
    process.exit(2);
  }
  const run = (program) => (args) => execFileSync(program, args, { encoding: "utf8", maxBuffer: 1 << 26 });
  try {
    const from = { version, repository, git: run("git"), gh: run("gh") };
    console.log(command === "before" ? versionsBefore({ ...from, count: Number(count) }).join() : JSON.stringify(previousManifest(from)));
  } catch (error) {
    console.error(process.env.GITHUB_ACTIONS === "true" ? `::error::${error.message.replaceAll("\n", " ")}` : error.message);
    process.exit(1);
  }
}
