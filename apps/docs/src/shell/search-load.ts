import type { ComponentType } from "react";
import type { Locale } from "~/i18n/locales";
import { loadSearchIndex } from "~/site/data";
import type { SearchProps } from "./search";

export type SearchComponent = ComponentType<SearchProps>;

let searchModule: Promise<SearchComponent> | null = null;

export function loadSearchComponent(): Promise<SearchComponent> {
  searchModule ??= import("./search").then(
    (m) => m.default,
    (error: unknown) => {
      searchModule = null;
      throw error;
    },
  );
  return searchModule;
}

// The index is the search's heavy part, so it loads when someone reaches for the search, not with every page.
export function prefetchSearch(locale: Locale): void {
  void loadSearchComponent().catch(() => undefined);
  void loadSearchIndex(locale).catch(() => undefined);
}
