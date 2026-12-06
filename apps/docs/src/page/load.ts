import { notFound } from "@tanstack/react-router";
import type { PageContent, PageLink, PageMeta, TocEntry } from "~/markdown/ast";
import { tocOf } from "~/markdown/plain";
import type { LocaleSite } from "~/site/data";

export interface LoadedPage {
  meta: Omit<PageMeta, "label">;
  content: PageContent;
  toc: TocEntry[];
  editBase: string;
  prev?: PageLink | undefined;
  next?: PageLink | undefined;
}

// The pages record is in reading order, so a page's neighbours in it are its previous and next page.
export function neighbours(pages: Record<string, string>, path: string): { prev?: PageLink; next?: PageLink } {
  const order = Object.keys(pages);
  const i = order.indexOf(path);
  const link = (at: number): PageLink | undefined => {
    const to = i < 0 ? undefined : order[at];
    const title = to === undefined ? undefined : pages[to];
    return to === undefined || title === undefined ? undefined : { path: to, title };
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
  const title = site.pages[path];
  const chunk = site.load[Object.keys(site.pages).indexOf(path)];
  if (title === undefined || !chunk) throw notFound();
  const content = (await chunk()).default;
  return {
    meta: { path, title, description: content.description, file: content.file },
    content,
    toc: tocOf(content.blocks),
    editBase: site.editBase,
    ...neighbours(site.pages, path),
  };
}
