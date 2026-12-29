import { screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { ORG, PROJECT, membership, myMembership, project, signedIn, user as person, whoAmI } from "~/test/fixtures";
import { available, key } from "~/test/fixtures/instance-account";
import { credential } from "~/test/fixtures/org";
import { defined } from "~/test/defined";
import { apiError, on, page, type ApiRequest } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import { PagePending } from "./route-pending-load";

const menu = () => within(defined(document.querySelector<HTMLElement>("[data-nav-sheet][data-open] [data-phone-nav]")));
const area = (name: string | RegExp) => menu().getByRole("button", { name });

async function open(path = "/settings/account/profile") {
  const app = await renderApp(path);
  await app.user.click(await within(await screen.findByRole("main")).findByRole("button", { name: "Open navigation" }));
  // Its bars are list items too, and no links.
  await waitFor(() => expect(menu().getAllByRole("link")).not.toHaveLength(0));
  return app;
}

describe("the console's menu on a phone, as installs and people differ", () => {
  beforeEach(asPhone);

  it("holds feedback and the legal pages of an install that has them", async () => {
    signedIn({ session: whoAmI({ feedback: true, legal: { imprint_url: "https://example.com/imprint", privacy_url: "https://example.com/privacy" } }) });
    const { user } = await open();
    expect(menu().getByRole("link", { name: /^Legal notice/ })).toHaveAttribute("href", "https://example.com/imprint");
    expect(menu().getByRole("link", { name: /^Privacy/ })).toHaveAttribute("href", "https://example.com/privacy");
    await user.click(menu().getByRole("button", { name: "Send feedback" }));
    expect(await screen.findByRole("dialog", { name: /feedback/i })).toBeInTheDocument();
  });

  it("opens and leads on though the next page's shape can't be loaded", async () => {
    const load = vi.spyOn(PagePending, "preload").mockRejectedValue(new Error("offline"));
    onTestFinished(() => load.mockRestore());
    signedIn();
    const { router, user } = await open();
    await user.click(menu().getAllByRole("link", { name: "Security" })[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe("/settings/account/security"));
  });

  it("lists only the legal page an install sets", async () => {
    signedIn({ session: whoAmI({ legal: { imprint_url: null, privacy_url: "https://example.com/privacy" } }) });
    await open();
    expect(menu().getByRole("link", { name: /^Privacy/ })).toBeInTheDocument();
    expect(menu().queryByRole("link", { name: /^Legal notice/ })).not.toBeInTheDocument();
  });

  it("creates a first organization for a person who has none", async () => {
    signedIn({
      session: whoAmI({ user: person({ is_instance_admin: false }), can_administer_instance: false, memberships: [] }),
      memberships: [],
      projects: [],
    });
    const { user } = await open();
    await user.click(menu().getByRole("button", { name: "Create organization" }));
    expect(await screen.findByRole("dialog", { name: "Create organization" })).toBeInTheDocument();
  });

  it("switches to another instance in the Kaeso app alone", async () => {
    const post = vi.fn();
    Object.defineProperty(window, "kaesoShell", { configurable: true, value: { platform: "windows", post } });
    onTestFinished(() => void Reflect.deleteProperty(window, "kaesoShell"));
    signedIn();
    const { user } = await open();
    await user.click(menu().getByRole("button", { name: "Switch" }));
    expect(post).toHaveBeenCalledWith({ type: "switch-instance" });
  });

  it("shows the pictures of the person and the organization, and marks what needs the person in every area", async () => {
    const picture = "/platform/v1/avatars/one";
    signedIn({
      session: whoAmI({ user: person({ avatar_url: picture }), memberships: [membership({ org_avatar_url: picture })] }),
      memberships: [myMembership({ org_avatar_url: picture })],
    });
    const soon = new Date(Date.now() + 86_400_000).toISOString();
    on("GET", "me/keys", page([key({ project_id: PROJECT, state: "active", expires_at: soon })]));
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    on("GET", "instance/updates", available({ can_apply: false }));
    const { user } = await open(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    expect(await menu().findByRole("button", { name: "Settings: a new version is ready" }, { timeout: 5000 })).toBeInTheDocument();
    expect(await menu().findByRole("link", { name: "API keys: one of your keys expires within 7 days" })).toBeInTheDocument();
    await user.click(area(/^Settings/));
    expect(menu().getByRole("link", { name: "Updates: a new version is ready" })).toBeInTheDocument();
    expect(document.querySelectorAll(`[data-nav-sheet] img[src="${picture}"]`).length).toBeGreaterThanOrEqual(1);
    await user.click(area("Home"));
    await user.click(menu().getByRole("button", { name: "Northwind Labs" }));
    expect(document.querySelectorAll(`[data-nav-sheet] img[src="${picture}"]`).length).toBeGreaterThanOrEqual(2);
  }, 15_000);

  it("says which providers have no access where there is no project to look at", async () => {
    signedIn({ projects: [] });
    on("GET", "orgs/:org/credentials", page([credential({ auth_error: "no_api_access" })]));
    await open(`/orgs/${ORG}`);
    expect(await menu().findByRole("link", { name: "Providers: a provider account has no API access" }, { timeout: 5000 })).toBeInTheDocument();
  }, 15_000);

  it("holds no more rows than it will list, and no name while the project's own is on its way", async () => {
    signedIn();
    window.localStorage.setItem("kaeso:sidebar-projects", "12");
    window.localStorage.setItem("kaeso:last", JSON.stringify({ org: ORG, project: PROJECT }));
    const never = () => new Promise(() => {});
    on("GET", "orgs/:org/projects", never);
    on("GET", "orgs/:org/projects/:project", never);
    const { user } = await open();
    await user.click(area("Home"));
    expect(within(menu().getByRole("group", { name: "Projects" })).getByRole("status").children).toHaveLength(5);
    await user.click(area("Project"));
    const place = defined(document.querySelector("[data-nav-sheet] header button[aria-expanded]"));
    expect(place).toHaveAccessibleDescription("Other projects and organizations");
    expect(place.querySelector(".truncate")).toBeEmptyDOMElement();
  });

  it("leaves the projects out for a person who may see neither the organization nor one of them", async () => {
    signedIn({
      session: whoAmI({
        user: person({ is_instance_admin: false }),
        can_administer_instance: false,
        can_create_orgs: false,
        memberships: [membership({ rights: ["usage.org.view"] })],
      }),
      memberships: [myMembership()],
      projects: [],
    });
    const { user } = await open();
    await user.click(area("Home"));
    await waitFor(() => expect(menu().queryByRole("group", { name: "Projects" })).not.toBeInTheDocument());
    expect(menu().getByRole("link", { name: "Analytics" })).toBeInTheDocument();
  });

  it("lists what the search found and says that not every key could be searched", async () => {
    signedIn({ projects: [project({ name: "Webshop" })] });
    on("GET", "orgs/:org/projects/:project/limits", page([]));
    on("GET", "orgs/:org/projects/:project/keys", (request: ApiRequest) => {
      if (request.query.has("search")) return apiError(500, "internal", "Not now");
      return request.query.has("after") ? page([]) : page([key({ name: "checkout-web" })], "more");
    });
    const { user } = await open(`/orgs/${ORG}/projects/${PROJECT}/limits`);
    await user.type(menu().getByRole("searchbox", { name: "Search" }), "web");
    expect(await menu().findByText("Not every key could be searched. Try again in a moment.", undefined, { timeout: 5000 })).toBeInTheDocument();
    expect(menu().getByRole("button", { name: /^Webhooks/ })).toBeInTheDocument();
  }, 15_000);
});
