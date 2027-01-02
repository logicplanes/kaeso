import demosJson from "~/generated/demos.json";

export interface DemoExample {
  id: string;
  title: string;
  description?: string;
  fn: string;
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

export interface DemoPage {
  slug: string;
  title: string;
  description: string;
  /** A part of another component: its examples and states have pages, it has none of its own. */
  part: boolean;
  examples: DemoExample[];
  kinds: DemoCell[];
  conditions: DemoCell[];
  hasStates: boolean;
}

export const demos: Record<string, DemoPage> = demosJson;
