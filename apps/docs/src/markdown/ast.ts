import type { CodeLang } from "@logicplanes/kaeso-ui/code-block";

export type { CodeLang };

export type CalloutKind = "note" | "tip" | "important" | "warning" | "caution";

export type Inline =
  | { t: "text"; v: string }
  | { t: "strong" | "em" | "del"; c: Inline[] }
  | { t: "code"; v: string }
  | { t: "br" }
  | { t: "link"; kind: "page" | "anchor" | "external" | "file"; href: string; title?: string; c: Inline[] }
  | Picture;

export interface Picture {
  t: "img";
  src: string;
  dark?: string;
  alt: string;
  title?: string;
  width?: number;
  height?: number;
}

export interface CodeTab {
  label: string;
  lang: CodeLang;
  code: string;
  title?: string;
}

export interface LinkCard {
  href: string;
  kind: "page" | "anchor";
  title: Inline[];
  description: Inline[];
}

export interface ListItem {
  task?: boolean;
  checked?: boolean;
  c: Block[];
}

export type Block =
  | { t: "heading"; level: 2 | 3 | 4 | 5 | 6; id: string; c: Inline[]; step?: number }
  | { t: "paragraph"; c: Inline[]; tight?: boolean }
  | { t: "list"; ordered: boolean; start: number; items: ListItem[] }
  | { t: "code"; lang: CodeLang; code: string; title?: string; wrap?: true; collapsed?: true }
  | { t: "codegroup"; tabs: CodeTab[]; collapsed?: true }
  | { t: "links"; items: LinkCard[] }
  | { t: "figure"; image: Picture }
  | { t: "diagram"; light: string; dark: string; width: number; height: number; focus?: number; title: string; description?: string }
  | { t: "quote"; c: Block[] }
  | { t: "callout"; kind: CalloutKind; c: Block[] }
  | { t: "table"; align: ("start" | "end")[]; head: Inline[][]; rows: Inline[][][] }
  | { t: "rule" };

export interface TocEntry {
  id: string;
  label: string;
  depth: 0 | 1;
}

// A page's own chunk: its blocks, and what only an open page shows, which the site module leaves out.
export interface PageContent {
  blocks: Block[];
  description: string;
  file: string;
}

export interface PageMeta {
  path: string;
  title: string;
  description: string;
  label: string;
  file: string;
}

export interface PageLink {
  path: string;
  title: string;
}

export interface NavItem {
  path: string;
  label: string;
  depth: 0 | 1 | 2;
}

export interface NavGroup {
  id: string;
  label?: string;
  items: NavItem[];
}

export interface SearchSection {
  id: string;
  label: string;
  level: number;
  text: string;
  more: string;
}

export interface SearchEntry {
  path: string;
  title: string;
  section?: string;
  description: string;
  sections: SearchSection[];
}
