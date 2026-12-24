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
  { name: "instance settings", path: "/settings/instance/general", shows: "Index the sign-in page" },
];
