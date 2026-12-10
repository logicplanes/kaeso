import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { DEFAULT_LOCALE, LANGUAGE_NAMES, LOCALES, localeOfPath, localePrefix, type Locale } from "../../src/i18n/locales.ts";
import { MESSAGES } from "../../src/i18n/messages/index.ts";
import { DIAGRAM_COMMAND, DIAGRAM_THEMES, diagramFile, diagramFiles, type DiagramJob } from "./diagram.ts";
import { contentHash, lastmodProblems, liveDate, readLastmod, readReleases } from "../../../../scripts/lastmod.mjs";
import { buildSite, type Site, type SitePage } from "./site.ts";

export interface Docs {
  contentDir: string;
  diagramDir: string;
  sites: Record<Locale, Site>;
  diagrams: DiagramJob[];
  dates: Record<string, string> | null;
  problems: string[];
}

export const lastmodCommand = (dir: string) => `${dir === "content" ? "" : `KAESO_DOCS_CONTENT=${dir} `}pnpm --filter kaeso-docs lastmod`;

export const changelogOf = (docsRoot: string) => join(docsRoot, "..", "..", "CHANGELOG.md");

// Beside content/, like diagrams/: the site's pages and the fixture pages each have their own.
export const lastmodFileOf = (contentDir: string) => join(dirname(resolve(contentDir)), "lastmod.json");

// A page's date follows its Markdown file, so a release's new {{version}} doesn't date every page that names it. Line
// endings don't count: a Windows checkout writes CRLF.
export const markdownHash = (text: string) => contentHash(text.replace(/\r\n?/g, "\n"));

export function pageHashes(sites: Record<Locale, Site>): Map<string, string> {
  return new Map(LOCALES.flatMap((locale) => sites[locale].pages.map((page) => [page.path, markdownHash(readFileSync(page.file, "utf8"))] as const)));
}

export const diagramDirOf = (contentDir: string) => join(dirname(resolve(contentDir)), "diagrams");

export function staleDiagrams(diagramDir: string, jobs: DiagramJob[]): string[] {
  const used = new Set(jobs.flatMap((j) => DIAGRAM_THEMES.map((t) => diagramFile(j.key, t))));
  return diagramFiles(diagramDir).filter((f) => !used.has(f));
}

const posix = (p: string) => p.split(sep).join("/");

function strayEntries(contentDir: string, repoRoot: string): string[] {
  return readdirSync(contentDir)
    .filter((name) => !name.startsWith(".") && !(LOCALES as readonly string[]).includes(name))
    .map((name) => `${posix(relative(repoRoot, join(contentDir, name)))}: put every page in a language folder (${LOCALES.join(", ")})`);
}

function translationProblems(sites: Record<Locale, Site>, repoRoot: string): string[] {
  const source = sites[DEFAULT_LOCALE];
  const english = new Map(source.pages.map((p) => [p.local, p]));
  const fileIn = (site: Site, local: string) => posix(relative(repoRoot, join(site.contentDir, local)));
  const problems: string[] = [];
  for (const locale of LOCALES.filter((l) => l !== DEFAULT_LOCALE)) {
    const site = sites[locale];
    const translated = new Map(site.pages.map((p) => [p.local, p]));
    for (const [local, page] of english) {
      const other = translated.get(local);
      if (!other) problems.push(`${fileIn(site, local)}: missing; translate ${page.rel}`);
      else if (other.meta.order !== page.meta.order)
        problems.push(`${other.rel}: its order is ${orderOf(other)}, but ${page.rel} has ${orderOf(page)}; a translation keeps the English order`);
    }
    for (const [local, page] of translated) {
      if (!english.has(local)) problems.push(`${page.rel}: has no English page; add ${fileIn(source, local)} or remove it`);
    }
  }
  return problems;
}

function reservedAddresses(site: Site): string[] {
  return site.pages.flatMap((page) => {
    const locale = localeOfPath(page.path);
    return locale === DEFAULT_LOCALE ? [] : [`${page.rel}: its address ${page.path} is where the ${LANGUAGE_NAMES[locale]} pages live; rename it`];
  });
}

const orderOf = (page: SitePage) => (page.meta.order === undefined ? "not set" : String(page.meta.order));

export function kaesoVersion(docsRoot: string): string {
  return (JSON.parse(readFileSync(join(docsRoot, "..", "..", "package.json"), "utf8")) as { version: string }).version;
}

const siteOptions = (locale: Locale, version: string, diagrams: string) => {
  const messages = MESSAGES[locale];
  return { prefix: localePrefix(locale), labels: { home: messages["nav.introduction"], overview: messages["nav.overview"] }, version, diagrams };
};

export function buildDocs(contentDir: string, repoRoot: string, version: string, diagramDir = diagramDirOf(contentDir), { dated = true } = {}): Docs {
  const rel = posix(relative(repoRoot, contentDir));
  if (!existsSync(contentDir)) {
    const empty = buildSite(join(contentDir, DEFAULT_LOCALE), repoRoot, siteOptions(DEFAULT_LOCALE, version, diagramDir));
    const sites = Object.fromEntries(LOCALES.map((l) => [l, empty])) as Record<Locale, Site>;
    return { contentDir, diagramDir, sites, diagrams: [], dates: null, problems: [`${rel} does not exist`] };
  }
  const sites = Object.fromEntries(
    LOCALES.map((locale) => [locale, buildSite(join(contentDir, locale), repoRoot, siteOptions(locale, version, diagramDir))]),
  ) as Record<Locale, Site>;
  const diagrams = LOCALES.flatMap((l) => sites[l].diagrams);
  const stale = staleDiagrams(diagramDir, diagrams).map(
    (f) => `${posix(relative(repoRoot, join(diagramDir, f)))}: no page draws this diagram any more; run \`${DIAGRAM_COMMAND}\` to remove it`,
  );
  const lastmodFile = lastmodFileOf(contentDir);
  const command = lastmodCommand(rel);
  const lastmod = dated ? readLastmod(lastmodFile, command) : null;
  const releases = lastmod ? readReleases(changelogOf(repoRoot)) : [];
  const dates = lastmod ? Object.fromEntries(Object.entries(lastmod.manifest).map(([page, entry]) => [page, liveDate(entry, releases)])) : null;
  const problems = [
    ...strayEntries(contentDir, repoRoot),
    ...LOCALES.flatMap((l) => sites[l].problems),
    ...stale,
    ...reservedAddresses(sites[DEFAULT_LOCALE]),
    ...translationProblems(sites, repoRoot),
    ...(lastmod ? lastmodProblems(lastmod, pageHashes(sites), posix(relative(repoRoot, lastmodFile)), command) : []),
  ];
  return { contentDir, diagramDir, sites, diagrams, dates, problems };
}
