import { notFound } from "@tanstack/react-router";
import type { PageContent, PageLink, PageMeta } from "~/markdown/ast";
import type { LocaleSite } from "~/site/data";

export interface LoadedPage {
  meta: PageMeta;
  content: PageContent;
  editBase: string;
  prev?: PageLink | undefined;
  next?: PageLink | undefined;
}

// The pages record is in reading order, so a page's neighbours in it are its previous and next page.
export function neighbours(pages: Record<string, PageMeta>, path: string): { prev?: PageLink; next?: PageLink } {
  const order = Object.keys(pages);
  const i = order.indexOf(path);
  const link = (at: number): PageLink | undefined => {
    const meta = i < 0 ? undefined : pages[order[at] ?? ""];
    return meta && { path: meta.path, title: meta.title };
  };
  const prev = link(i - 1);
  const next = link(i + 1);
  return { ...(prev ? { prev } : {}), ...(next ? { next } : {}) };
}

export function pagePath(prefix: string, splat: string | undefined): string {
  const rest = (splat ?? "").replace(/^\/+|\/+$/g, "");
  return rest ? `${prefix}/${rest}` : prefix || "/";
}

export async function loadPage(site: LocaleSite, path: string): Promise<LoadedPage> {
  const meta = site.pages[path];
  const chunk = site.load[path];
  if (!meta || !chunk) throw notFound();
  return { meta, content: (await chunk()).default, editBase: site.editBase, ...neighbours(site.pages, path) };
}
