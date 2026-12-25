import { expect, it } from "vitest";
import { pageLabel } from "./page-label";

it.each([
  ["/orgs/org_1/projects/proj_1/keys", "API keys"],
  ["/orgs/org_1/projects", "Projects"],
  ["/settings/account/profile", "Profile"],
  ["/settings/orgs/org_1/members", "Members"],
  ["/settings/instance/general", "General"],
  ["/orgs/org_1/projects/proj_1/no-such-page", undefined],
  ["/settings/account", "Profile"],
  ["/settings/instance", "General"],
  ["/settings/orgs/org_1", "General"],
  ["/orgs/org_1", "Overview"],
  ["/orgs/org_1/projects/proj_1", "Overview"],
  ["/settings/about", "About"],
  ["/settings/elsewhere", undefined],
  ["/sign-in", undefined],
])("names the page at %s as the navigation does", (pathname, label) => {
  expect(pageLabel(pathname)).toBe(label);
});
