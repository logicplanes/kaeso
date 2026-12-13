import { posix } from "node:path";

import type { NavGroup } from "../../src/markdown/ast.ts";

import type { Site, SitePage } from "./site.ts";

const base = (siteUrl: string) => siteUrl.replace(/\/+$/, "");

export function markdownFile(path: string): string {
  return path === "/" ? "index.md" : `${path.slice(1)}.md`;
}

export function markdownUrl(siteUrl: string, path: string): string {
  return `${base(siteUrl)}/${markdownFile(path)}`;
}

export type Published = (file: string) => string | undefined;

const FENCE = /^\s*(```|~~~)/;
const LINK = /\]\(([^)\s]+)((?:\s+"[^"]*")?)\)/g;
const EXTERNAL = /^(?:[a-z][a-z0-9+.-]*:|#|\/)/i;

function withSiteLinks(site: Site, page: SitePage, siteUrl: string, published: Published): string {
  const byLocal = new Map(site.pages.map((p) => [p.local, p]));
  const folder = posix.dirname(page.local);
  const rewrite = (line: string) =>
    line.replace(LINK, (whole, href: string, title: string) => {
      if (EXTERNAL.test(href)) return whole;
      const [file = "", ...hash] = href.split("#");
      const target = byLocal.get(posix.normalize(posix.join(folder, file)));
      if (!target) {
        const url = published(posix.normalize(posix.join(posix.dirname(page.rel), file)));
        return url ? `](${url}${title})` : whole;
      }
      return `](${markdownUrl(siteUrl, target.path)}${hash.length ? `#${hash.join("#")}` : ""}${title})`;
    });
  let fenced = false;
  return (page.lexed.source ?? "")
    .split("\n")
    .map((line) => {
      if (FENCE.test(line)) {
        fenced = !fenced;
        return line;
      }
      return fenced ? line : rewrite(line);
    })
    .join("\n");
}

export function pageMarkdown(site: Site, page: SitePage, siteUrl: string, published: Published = () => undefined): string {
  const body = withSiteLinks(site, page, siteUrl, published).trim();
  const heading = page.lexed.h1 === undefined ? [`# ${page.meta.title}`, ""] : [];
  return [...heading, body, ""].join("\n");
}

function links(site: Site, group: NavGroup, siteUrl: string): string[] {
  const metas = new Map(site.metas.map((m) => [m.path, m]));
  return group.items.flatMap((item) => {
    const meta = metas.get(item.path);
    return meta ? [`- [${meta.title}](${markdownUrl(siteUrl, item.path)}): ${meta.description}`] : [];
  });
}

export function llmsIndex(site: Site, siteName: string, siteUrl: string): string {
  const home = site.metas.find((m) => m.path === site.nav.find((g) => g.label === undefined)?.items[0]?.path);
  return [
    `# ${siteName}`,
    "",
    ...(home ? [`> ${home.description}`, ""] : []),
    ...site.nav.flatMap((group) => {
      const items = links(site, group, siteUrl);
      return items.length ? [`## ${group.label ?? group.items[0]?.label ?? group.id}`, "", ...items, ""] : [];
    }),
  ].join("\n");
}
