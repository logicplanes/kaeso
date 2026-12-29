const org = "/orgs/org_northwind";
const project = `${org}/projects/proj_checkout`;

export interface Page {
  name: string;
  path: string;
  /** A text of its content, which neither the frame in its place nor the sidebar has. */
  shows: string;
}

/** One page of each kind the console has. */
export const PAGES: Page[] = [
  { name: "sign-in", path: "/sign-in", shows: "Email" },
  { name: "an organization's overview", path: org, shows: "Support triage" },
  { name: "a project's overview", path: project, shows: "gpt-5.4-mini" },
  { name: "limits", path: `${project}/limits`, shows: "$12.50 of $50.00" },
  { name: "request logs", path: `${project}/logs`, shows: "gpt-5.4-mini" },
  { name: "account settings", path: "/settings/account/profile", shows: "usr_ada" },
  { name: "instance settings", path: "/settings/instance/general", shows: "Open to search engines" },
];

/** Pages whose rounds or code are counted beside those: the ones src/boot.js asks for more than others need, and the boards of usage. */
export const NAMED: Page[] = [
  { name: "an organization's analytics", path: `${org}/analytics`, shows: "GPT-6.2 Sol" },
  { name: "a project's analytics", path: `${project}/analytics`, shows: "GPT-6.2 Sol" },
  { name: "models", path: `${project}/models`, shows: "claude-sonnet-4-5" },
  { name: "playground", path: `${project}/playground`, shows: "Send a prompt below to start." },
  { name: "providers", path: `${org}/providers`, shows: "Add provider key" },
];

/**
 * After how many rounds of the gateway's answers a page's content stands there. In the first come who is signed in and what
 * src/boot.js asks for by the page's address, in the second what the page asks for itself, and what src/boot.js asks for once
 * it knows the rights.
 */
export const ROUNDS: Record<string, number> = {
  "an organization's overview": 2,
  "a project's overview": 2,
  "an organization's analytics": 2,
  "a project's analytics": 2,
  limits: 2,
  "request logs": 2,
  models: 2,
  playground: 2,
  providers: 2,
};

/**
 * The console's code and styles that may be asked for before a page's content stands there, packed: with what its parts ask for
 * by themselves, which scripts/budget.mjs doesn't see. A dialog, a menu, an editor or a chart that shows in here is loaded too
 * early: `onPress`, `lazyReady` or `whenStill` (src/shell/) bring it after the content. Lower these when a page gets lighter.
 */
export const CODE: Record<string, { kB: number; files: number }> = {
  "an organization's overview": { kB: 337, files: 83 },
  "a project's overview": { kB: 361, files: 99 },
  "an organization's analytics": { kB: 513, files: 176 },
  "a project's analytics": { kB: 510, files: 172 },
  "request logs": { kB: 513, files: 194 },
  playground: { kB: 396, files: 124 },
  providers: { kB: 381, files: 127 },
};
