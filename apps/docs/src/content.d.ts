declare module "virtual:kaeso-docs/site/*" {
  import type { NavGroup, PageContent } from "~/markdown/ast";
  export const editBase: string;
  export const stars: number | null;
  export const nav: NavGroup[];
  export const pages: Record<string, string>;
  export const load: (() => Promise<{ default: PageContent }>)[];
}

declare module "virtual:kaeso-docs/search/*" {
  import type { SearchEntry } from "~/markdown/ast";
  const index: SearchEntry[];
  export default index;
}
