import demosJson from "~/generated/demos.json";
import docPagesJson from "~/generated/doc-pages.json";

export interface DemoExample {
  id: string;
  title: string;
  description?: string;
  fn: string;
  code: string;
  minHeight?: number;
}

/** One kind or one state of a component, drawn beside the others. */
export interface DemoCell {
  name: string;
  /** A few words on when to take it. */
  says?: string;
  fn: string;
  /** Takes a row of its own. */
  wide?: boolean;
}

export interface DemoSnippet {
  fn: string;
  code: string;
}

export interface DemoPage {
  slug: string;
  title: string;
  description: string;
  /** Its family in the menu, one of families.json; none once it moved. */
  group?: string;
  /** The page is gone: where its address leads (the overview without `to`) and why, in one sentence. */
  moved?: { to?: string; says: string };
  /** When another component fits better, and which. */
  instead?: { when: string; use: string }[];
  entry?: string;
  import?: string;
  /** What stands in the component's place while its code loads: a state of it, so it has no entry of its own. */
  pending?: string;
  barrel?: boolean;
  source?: string;
  keyboard?: string[][];
  a11y?: string[];
  examples: DemoExample[];
  kinds: DemoCell[];
  conditions: DemoCell[];
  dos: DemoSnippet[];
  donts: DemoSnippet[];
  hasStates: boolean;
}

export interface DocProp {
  name: string;
  type: string;
  default: string | null;
  description: string;
}

export interface DocPageData {
  /** Relative to the repository: the file the page's main component is written in, or its folder. */
  source: string;
  importLine: string;
  /** The imports, data and parts the page's examples share, for Copy page; empty when that is the import line. */
  uses: string;
  /** Each example without them, by id. */
  snippets: Record<string, string>;
  props: DocProp[];
}

export const demos: Record<string, DemoPage> = demosJson;
export const docPages: Record<string, DocPageData> = docPagesJson;
