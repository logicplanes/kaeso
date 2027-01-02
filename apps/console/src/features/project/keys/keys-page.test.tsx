import { act, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { NOW, ORG, PROJECT, signedIn, whoAmI, without } from "~/test/fixtures";
import { apiKey, listed, usageRow, projectData, projectMember, projectPath, serviceAccount } from "~/test/fixtures/project";
import { OTHER_USER, memberRights } from "~/test/fixtures/org";
import { createdKey } from "~/test/fixtures/shell";
import { setViewAs, viewAsMember } from "~/auth/view-as";
import { apiError, on, requests } from "~/test/network";
import { asPhone, onScreen } from "~/test/phone";
import { renderApp } from "~/test/render";
import { queryClient } from "~/query";

const KEYS = "orgs/:org/projects/:project/keys";
const keyRequests = () => requests("GET", KEYS).map((r) => Object.fromEntries(r.query));

describe("KeysPage", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("groups every key by state under All and shows each key's expiry, owner and last use", async () => {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(NOW);
    signedIn();
    projectData({
      members: [projectMember()],
      accounts: [serviceAccount()],
      keys: [
        apiKey({ last_used_at: "2026-10-15T11:00:00Z" }),
        apiKey({ id: "key_batch", name: "nightly-batch", state: "disabled", principal: { kind: "service_account", id: "sa_deploy" }, access: "both" }),
        apiKey({
          id: "key_soon",
          name: "expiring-soon",
          expires_at: new Date(Date.now() + 3 * 86_400_000).toISOString(),
          principal: { kind: "user", id: "usr_grace" },
        }),
        apiKey({ id: "key_old", name: "old-key", state: "expired", expires_at: "2026-09-01T12:00:00Z" }),
      ],
    });
    await renderApp(projectPath("keys?scope=all"));

    await screen.findByRole("gridcell", { name: /checkout-web/ });
    const grid = screen.getByRole("grid", { name: "Keys" });
    expect(within(grid).getByRole("button", { name: /Active/ })).toHaveTextContent("2");
    expect(within(grid).getByRole("button", { name: /Disabled/ })).toHaveTextContent("1");
    expect(within(grid).getByRole("button", { name: /Expired/ })).toHaveTextContent("1");
    const web = within(grid).getByRole("gridcell", { name: /checkout-web/ });
    expect(web).toHaveTextContent("Never expires");
    expect(within(web).getByRole("img", { name: "Ada Okafor" })).toBeInTheDocument();
    expect(within(grid).getByRole("gridcell", { name: /expiring-soon/ })).toHaveTextContent("Never used");
    expect(within(grid).getByRole("gridcell", { name: /expiring-soon/ })).toHaveTextContent(/Expires in \d d/);
    expect(within(grid).getByRole("gridcell", { name: /expiring-soon/ })).toHaveTextContent(/Grace Hopper|G/);
    expect(within(grid).getByRole("gridcell", { name: /old-key/ })).toHaveTextContent(/Expired/);
    const account = within(within(grid).getByRole("gridcell", { name: /nightly-batch/ })).getByRole("img", { name: "ci-deploy" });
    expect(account).toHaveTextContent("");
    expect(account.querySelector("svg")).not.toBeNull();
    expect(within(grid).getByRole("gridcell", { name: /nightly-batch/ })).not.toHaveTextContent("Disabled");
  });

  it("shows the address beside owners with the same name", async () => {
    asPhone();
    signedIn();
    const named = (id: string, email: string) => projectMember({ user: { ...projectMember().user, id, name: "Grace Hopper", email } });
    projectData({
      members: [named("usr_grace", "grace@example.com"), named("usr_namesake", "namesake@example.com")],
      keys: [
        apiKey({ id: "key_a", name: "first", principal: { kind: "user", id: "usr_grace" } }),
        apiKey({ id: "key_b", name: "second", principal: { kind: "user", id: "usr_namesake" } }),
        apiKey({ id: "key_c", name: "third" }),
      ],
    });
    await renderApp(projectPath("keys?scope=all"));
    await waitFor(() => expect(screen.getByRole("gridcell", { name: /first/ })).toHaveTextContent("Grace Hopper (grace@example.com)"));
    expect(screen.getByRole("gridcell", { name: /second/ })).toHaveTextContent("Grace Hopper (namesake@example.com)");
    expect(screen.getByRole("gridcell", { name: /third/ })).not.toHaveTextContent("@example.com");
  });

  it("on a phone, says in place of the last use that a key stops within two weeks or has expired, and for whom", async () => {
    asPhone();
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(NOW);
    signedIn();
    const inDays = (days: number) => new Date(Date.now() + days * 86_400_000).toISOString();
    projectData({
      members: [projectMember()],
      keys: [
        apiKey({ last_used_at: "2026-10-15T11:00:00Z", expires_at: inDays(15) }),
        apiKey({ id: "key_soon", name: "expiring-soon", expires_at: inDays(5), access: "both" }),
        apiKey({ id: "key_new", name: "replaced", expires_at: inDays(20), replaced_by: "key_web" }),
        apiKey({ id: "key_old", name: "old-key", state: "expired", expires_at: "2026-09-01T12:00:00Z" }),
        apiKey({ id: "key_off", name: "switched-off", state: "disabled", expires_at: "2026-09-01T12:00:00Z" }),
      ],
    });
    await renderApp(projectPath("keys?scope=all"));

    const row = async (name: RegExp) => within(await screen.findByRole("gridcell", { name }));
    expect((await row(/expiring-soon/)).getByText("Expires in 5 days")).toHaveClass("text-warning-text");
    // Which keys can manage things is seen here too, before the owner, who gives way.
    expect((await row(/expiring-soon/)).getByText("Platform API")).toHaveClass("shrink-0");
    expect((await row(/checkout-web/)).queryByText("Platform API")).toBeNull();
    expect((await row(/replaced/)).getByText(/^Replaced; stops/)).toHaveClass("text-warning-text");
    expect((await row(/old-key/)).getByText("Expired")).toHaveClass("text-danger-text");
    expect((await row(/checkout-web/)).queryByText(/Expires/)).toBeNull();
    expect((await row(/checkout-web/)).getByText(/^Used/)).toBeInTheDocument();
    expect((await row(/switched-off/)).queryByText("Expired")).toBeNull();
    expect((await row(/checkout-web/)).getByText("Ada Okafor")).toBeInTheDocument();
  });

  it.each([
    [819, false],
    [820, true],
  ])("at %dpx beside the rail, leaves a key's name the room of its expiry, and says there only what ends soon", async (width, column) => {
    onScreen({ width });
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(NOW);
    signedIn();
    const inDays = (days: number) => new Date(Date.now() + days * 86_400_000).toISOString();
    projectData({
      members: [projectMember()],
      keys: [
        apiKey({ last_used_at: "2026-10-15T11:00:00Z", expires_at: inDays(30) }),
        apiKey({ id: "key_soon", name: "expiring-soon", last_used_at: "2026-10-15T11:00:00Z", expires_at: inDays(5) }),
      ],
    });
    await renderApp(projectPath("keys"));
    const row = await screen.findByRole("gridcell", { name: /checkout-web/ });
    const soon = screen.getByRole("gridcell", { name: /expiring-soon/ });
    expect(screen.queryAllByText("Expires")).toHaveLength(column ? 1 : 0);
    expect(within(row).queryAllByText("Expires in 30 days")).toHaveLength(column ? 1 : 0);
    expect(within(row).getByText(/^Used/)).toBeInTheDocument();
    expect(within(soon).getByText("Expires in 5 days")).toBeInTheDocument();
    expect(within(soon).queryAllByText(/^Used/)).toHaveLength(column ? 1 : 0);
  });

  it("on a phone, says once whose a key is, by name, and never by an id while the name is still loading", async () => {
    asPhone();
    signedIn();
    projectData({ keys: [apiKey({ principal: { kind: "user", id: "usr_grace" } })] });
    const grace = projectMember({ user: { ...projectMember().user, id: "usr_grace", name: "Grace Hopper" } });
    let answer = () => {};
    const late = new Promise<void>((resolve) => (answer = resolve));
    on("GET", "orgs/:org/projects/:project/members", () => late.then(() => ({ data: [grace], has_more: false, next_cursor: null })));
    await renderApp(projectPath("keys"));
    const row = (await screen.findByRole("gridcell", { name: /checkout-web/ })).closest<HTMLElement>('[role="row"]') ?? document.body;
    expect(row).not.toHaveTextContent("usr_grace");
    act(() => answer());
    expect(await within(row).findByText("Grace Hopper")).toBeInTheDocument();
    // The name stands where a wide row has the picture, whose letter would say it again.
    expect(within(row).queryByText("G")).toBeNull();
  });

  it("on a phone, leaves the figures out when they can't load", async () => {
    asPhone();
    signedIn();
    projectData({ keys: [apiKey()], members: [projectMember()] });
    on("GET", "orgs/:org/projects/:project/usage", apiError(400, "invalid_request", "No figures."));
    await renderApp(projectPath("keys"));
    const row = await screen.findByRole("row", { name: /checkout-web/ });
    await waitFor(() => expect(requests("GET", "orgs/:org/projects/:project/usage")).not.toHaveLength(0));
    await waitFor(() => expect(row.querySelector(".animate-skeleton")).toBeNull());
    expect(row).not.toHaveTextContent("$");
  });

  it("on a phone, counts a key's requests for someone who may not see costs", async () => {
    asPhone();
    signedIn({ projectRights: without("costs.view") });
    projectData({ keys: [apiKey(), apiKey({ id: "key_idle", name: "idle" })], members: [projectMember()] });
    on("GET", "orgs/:org/projects/:project/usage", { data: [usageRow({ key: "key_web", requests: 4321 })] });
    await renderApp(projectPath("keys"));
    expect(await within(await screen.findByRole("row", { name: /checkout-web/ })).findByText("4,321")).toBeInTheDocument();
    expect(within(screen.getByRole("row", { name: /idle/ })).getByText("0")).toBeInTheDocument();
    expect(await screen.findByText("Requests, 30 days")).toBeInTheDocument();
    expect(screen.queryByText("Cost, 30 days")).not.toBeInTheDocument();
  });

  it("on a phone, names the owner the keys are narrowed to under the bar, and a tap shows everyone's again", async () => {
    asPhone();
    signedIn();
    projectData({ keys: [apiKey()], members: [projectMember()] });
    const { user, router } = await renderApp(projectPath("keys?owner=user:usr_ada&sort=used"));

    const chip = await screen.findByRole("button", { name: "Remove the Owner filter" });
    // The order isn't a filter: it hides no key.
    expect(screen.getByRole("button", { name: "Filters, 1 set" })).toHaveTextContent("1");
    await user.click(chip);
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("owner"));
    expect(screen.getByRole("button", { name: "Filters" })).toBeInTheDocument();
  });

  it("shows an owner's picture on their keys, or their initial without one", async () => {
    signedIn({ session: whoAmI({ user: { ...whoAmI().user, avatar_url: "/avatars/ada.webp" } }) });
    projectData({
      members: [projectMember({ user: { avatar_url: "/avatars/grace.webp" } }), projectMember({ user: { id: "usr_alan", name: "Alan Turing" } })],
      keys: [
        apiKey(),
        apiKey({ id: "key_grace", name: "grace-key", principal: { kind: "user", id: "usr_grace" } }),
        apiKey({ id: "key_alan", name: "alan-key", principal: { kind: "user", id: "usr_alan" } }),
      ],
    });
    await renderApp(projectPath("keys"));

    const grid = await screen.findByRole("grid", { name: "Keys" });
    const cell = (name: RegExp) => within(grid).getByRole("gridcell", { name });
    await waitFor(() => expect(cell(/grace-key/).querySelector('img[src="/avatars/grace.webp"]')).not.toBeNull());
    expect(cell(/checkout-web/).querySelector('img[src="/avatars/ada.webp"]')).not.toBeNull();
    expect(within(cell(/alan-key/)).getByRole("img", { name: "Alan Turing" })).toHaveTextContent("A");
    expect(cell(/alan-key/).querySelector("img[src]")).toBeNull();
  });

  it("shows no id in an owner's place while their name is on its way", async () => {
    signedIn();
    projectData({ keys: [apiKey({ principal: { kind: "user", id: "usr_grace" } })] });
    let answer = () => {};
    on("GET", "orgs/:org/projects/:project/members", () => new Promise((resolve) => (answer = () => resolve(listed([projectMember()])))));
    await renderApp(projectPath("keys"));
    const row = await screen.findByRole("gridcell", { name: /checkout-web/ });
    expect(row).not.toHaveTextContent("usr_grace");
    expect(within(row).queryByRole("img", { name: /usr_grace/ })).not.toBeInTheDocument();
    answer();
    await waitFor(() => expect(within(screen.getByRole("gridcell", { name: /checkout-web/ })).getByRole("img", { name: "Grace Hopper" })).toBeInTheDocument());
  });

  it("keeps the header's other two buttons in a menu below 1280px, where they pushed the title out", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    const { user, router } = await renderApp(projectPath("keys"));
    await screen.findByRole("gridcell", { name: /checkout-web/ });
    expect(screen.queryByRole("button", { name: "Identity provider tokens" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "More actions" }));
    expect((await screen.findAllByRole("menuitem")).map((item) => item.textContent)).toEqual(["Identity provider tokens", "Connect a coding tool"]);
    await user.click(screen.getByRole("menuitem", { name: "Connect a coding tool" }));
    expect(await screen.findByRole("dialog", { name: "Connect a coding tool" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "More actions" }));
    await user.click(await screen.findByRole("menuitem", { name: "Identity provider tokens" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ tokenEntry: "all" }));
  });

  it("shows only active keys under Active", async () => {
    signedIn();
    projectData({
      keys: [
        apiKey(),
        apiKey({ id: "key_batch", name: "nightly-batch", state: "disabled" }),
        apiKey({ id: "key_old", name: "old-key", state: "expired", expires_at: "2026-09-01T12:00:00Z" }),
      ],
    });
    await renderApp(projectPath("keys"));

    await screen.findByRole("gridcell", { name: /checkout-web/ });
    const grid = screen.getByRole("grid", { name: "Keys" });
    expect(screen.getByRole("tab", { name: "Active" })).toHaveAttribute("aria-selected", "true");
    expect(within(grid).getAllByRole("gridcell")).toHaveLength(1);
    expect(within(grid).queryByRole("gridcell", { name: /nightly-batch/ })).not.toBeInTheDocument();
    expect(within(grid).queryByRole("gridcell", { name: /old-key/ })).not.toBeInTheDocument();
    expect(within(grid).queryByRole("button", { name: /Disabled/ })).not.toBeInTheDocument();
  });

  it("says where the other keys are when none is active", async () => {
    signedIn();
    projectData({ keys: [apiKey({ id: "key_batch", name: "nightly-batch", state: "disabled" })] });
    const { user, router } = await renderApp(projectPath("keys"));

    expect(await screen.findByText("No active keys")).toBeInTheDocument();
    expect(screen.getByText("Disabled and expired keys are under All.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Show all keys" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ scope: "all" }));
    expect(await screen.findByRole("gridcell", { name: /nightly-batch/ })).toBeInTheDocument();
  });

  it("offers to create the first key when the project has none", async () => {
    signedIn();
    projectData();
    const { user } = await renderApp(projectPath("keys"));

    expect(await screen.findByText("No keys yet")).toBeInTheDocument();
    expect(screen.getByText("Apps send a key with every request; each key gets its own limits and logs.")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /^Read about keys/ })).toHaveAttribute("href", "https://docs.kaeso.app/console/api-keys");
    expect(screen.queryByRole("searchbox", { name: "Search keys" })).not.toBeInTheDocument();
    const buttons = screen.getAllByRole("button", { name: "Create key" });
    expect(buttons).toHaveLength(1);
    await user.click(buttons[0] as HTMLElement);
    expect(await screen.findByRole("dialog", { name: /Create key/ })).toBeInTheDocument();
  });

  it("opens the create dialog straight away from ?create=true", async () => {
    signedIn();
    projectData();
    const { user, router } = await renderApp(projectPath("keys?create=true"));
    expect(await screen.findByRole("dialog", { name: /Create key/ })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("filters by owner from the URL and clears the filter", async () => {
    signedIn();
    projectData({ members: [projectMember()], accounts: [serviceAccount()] });
    const { user } = await renderApp(projectPath("keys?owner=user:usr_grace"));

    expect(await screen.findByText("No keys match these filters")).toBeInTheDocument();
    expect(screen.getByText("Remove a filter or clear the search to see more keys.")).toBeInTheDocument();
    expect(keyRequests()).toContainEqual({ user: "usr_grace", include_archived: "true", limit: "1000" });
    await user.click(screen.getByRole("button", { name: "Clear filters" }));
    expect(await screen.findByText("No keys yet")).toBeInTheDocument();
    expect(keyRequests()).toContainEqual({ include_archived: "true", limit: "1000" });
  });

  it("asks for a service account's keys and for archived keys", async () => {
    signedIn();
    projectData({ accounts: [serviceAccount()] });
    await renderApp(projectPath("keys?owner=sa:sa_deploy&scope=all"));

    expect(await screen.findByText("No keys match these filters")).toBeInTheDocument();
    expect(keyRequests()).toContainEqual({ service_account: "sa_deploy", include_archived: "true", limit: "1000" });
    expect(screen.getByRole("tab", { name: "All" })).toHaveAttribute("aria-selected", "true");
  });

  it("includes archived keys when the All tab is chosen", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    const { user } = await renderApp(projectPath("keys"));

    await screen.findByRole("gridcell", { name: /checkout-web/ });
    await user.click(screen.getByRole("tab", { name: "All" }));
    await waitFor(() => expect(keyRequests()).toContainEqual({ include_archived: "true", limit: "1000" }));
  });

  it("lists only the archived keys under Archived, and says when there are none", async () => {
    signedIn();
    projectData({ keys: [apiKey(), apiKey({ id: "key_old", name: "old-batch", state: "archived" })] });
    const { user, router } = await renderApp(projectPath("keys"));
    await screen.findByRole("gridcell", { name: /checkout-web/ });
    expect(screen.getAllByRole("tab").map((tab) => tab.textContent)).toEqual(["Active", "Archived", "All"]);
    await user.click(screen.getByRole("tab", { name: "Archived" }));
    expect(await screen.findByRole("gridcell", { name: /old-batch/ })).toBeInTheDocument();
    expect(screen.queryByRole("gridcell", { name: /checkout-web/ })).not.toBeInTheDocument();
    expect(router.state.location.search).toEqual({ scope: "archived" });
  });

  it("says when no key is archived", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    await renderApp(projectPath("keys?scope=archived"));
    expect(await screen.findByText("No archived keys")).toBeInTheDocument();
  });

  it("filters by a member chosen in the owner picker", async () => {
    signedIn();
    projectData({ keys: [apiKey()], members: [projectMember()], accounts: [serviceAccount()] });
    const { user } = await renderApp(projectPath("keys"));

    await screen.findByRole("gridcell", { name: /checkout-web/ });
    await user.click(screen.getByRole("combobox", { name: "Whose keys" }));
    expect(await screen.findByRole("option", { name: "ci-deploy (service account)" })).toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: "Grace Hopper" }));
    await waitFor(() => expect(keyRequests()).toContainEqual({ user: "usr_grace", include_archived: "true", limit: "1000" }));
  });

  it("asks for the service accounts once and offers only active ones as owners", async () => {
    signedIn();
    projectData({
      keys: [apiKey()],
      members: [projectMember()],
      accounts: [serviceAccount(), serviceAccount({ id: "sa_old", name: "retired-job", archived_at: NOW })],
    });
    const { user } = await renderApp(projectPath("keys"));

    await screen.findByRole("gridcell", { name: /checkout-web/ });
    await user.click(screen.getByRole("combobox", { name: "Whose keys" }));
    expect(await screen.findByRole("option", { name: "ci-deploy (service account)" })).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: "retired-job (service account)" })).not.toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/service-accounts").map((r) => r.query.get("include_archived"))).toEqual(["true"]);
  });

  it("reads every page of keys", async () => {
    signedIn();
    projectData();
    on("GET", KEYS, ({ query }: { query: URLSearchParams }) =>
      query.get("after") === "cur_2" ? listed([apiKey({ id: "key_two", name: "second-page" })]) : listed([apiKey()], "cur_2"),
    );
    await renderApp(projectPath("keys"));

    expect(await screen.findByRole("gridcell", { name: /second-page/ })).toBeInTheDocument();
    expect(screen.getByRole("gridcell", { name: /checkout-web/ })).toBeInTheDocument();
  });

  it("says under a key's name what it can do beyond models, at every width of a list with columns", async () => {
    const resize = onScreen({ width: 1440, height: 900 });
    signedIn();
    projectData({
      members: [projectMember()],
      keys: [apiKey(), apiKey({ id: "key_ci", name: "ci-deploy", access: "platform" }), apiKey({ id: "key_tf", name: "terraform", access: "both" })],
    });
    await renderApp(projectPath("keys"));
    const row = async (name: RegExp) => within(await screen.findByRole("gridcell", { name }));
    for (const width of [1440, 1300, 1024, 700]) {
      resize({ width, height: 900 });
      expect((await row(/ci-deploy/)).getByText("Platform API")).toBeInTheDocument();
      expect((await row(/terraform/)).getByText("Models and Platform API")).toBeInTheDocument();
      expect((await row(/checkout-web/)).queryByText(/Models|Platform API/)).toBeNull();
    }
  });

  it("names the owners once the keys' names have their room, and shows their pictures before", async () => {
    const resize = onScreen({ width: 1320, height: 900 });
    signedIn();
    projectData({ members: [projectMember()], keys: [apiKey()] });
    await renderApp(projectPath("keys"));
    const cell = await screen.findByRole("gridcell", { name: /checkout-web/ });
    await waitFor(() => expect(cell).toHaveTextContent("Ada Okafor"));
    expect(screen.getByText("Owner")).toBeInTheDocument();
    resize({ width: 1319, height: 900 });
    expect(cell).not.toHaveTextContent("Ada Okafor");
    expect(within(cell).getByRole("img", { name: "Ada Okafor" })).toBeInTheDocument();
    expect(screen.queryByText("Owner")).toBeNull();
  });

  it("holds an owner's place in a wide window until their name is in", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({ matches: false, media: query, addEventListener() {}, removeEventListener() {} }));
    onTestFinished(() => void vi.unstubAllGlobals());
    signedIn();
    projectData({ keys: [apiKey({ principal: { kind: "user", id: "usr_grace" } })] });
    let arrive = (_: unknown) => {};
    on("GET", "orgs/:org/projects/:project/members", () => new Promise((resolve) => (arrive = resolve)));
    await renderApp(projectPath("keys"));
    const row = await screen.findByRole("row", { name: /checkout-web/ });
    expect(within(row).getByRole("status")).toBeInTheDocument();
    arrive(listed([projectMember()]));
    await waitFor(() => expect(within(row).queryByRole("status")).not.toBeInTheDocument());
    expect(row).toHaveTextContent("Grace Hopper");
  });

  it("shows the one command that connects coding tools to this project, from the header and the empty page", async () => {
    // The test window is 1024px wide; the header shows every button from 1280px.
    vi.stubGlobal("matchMedia", (query: string) => ({ matches: false, media: query, addEventListener() {}, removeEventListener() {} }));
    onTestFinished(() => void vi.unstubAllGlobals());
    signedIn();
    projectData({ keys: [apiKey()] });
    const { user } = await renderApp(projectPath("keys"));

    await screen.findByRole("gridcell", { name: /checkout-web/ });
    await user.click(screen.getByRole("button", { name: "Connect a coding tool" }));
    const dialog = await screen.findByRole("dialog", { name: "Connect a coding tool" });
    const command = `kaeso setup --instance ${window.location.origin} --org ${ORG} --project ${PROJECT}`;
    expect(dialog).toHaveTextContent(command);
    expect(within(dialog).getByRole("button", { name: "Copy the setup command" })).toBeInTheDocument();
    expect(within(dialog).getByRole("link", { name: /^Install the kaeso command/ })).toHaveAttribute("href", "https://docs.kaeso.app/cli/install");
    expect(within(dialog).getByRole("link", { name: /^Read about kaeso setup/ })).toHaveAttribute("href", "https://docs.kaeso.app/cli/setup");
    await user.click(within(dialog).getAllByRole("button", { name: "Close" }).at(-1) as HTMLElement);
    await waitFor(() => expect(dialog).not.toBeInTheDocument());
  });

  it("offers the setup command on the empty page and never without the right to create one's own keys", async () => {
    signedIn();
    projectData();
    const { user } = await renderApp(projectPath("keys"));
    expect(await screen.findByText("No keys yet")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Connect a coding tool" }));
    expect(await screen.findByRole("dialog", { name: "Connect a coding tool" })).toBeInTheDocument();
  });

  it("offers no creating without the right", async () => {
    signedIn({ projectRights: without("keys.own.create", "keys.all.create") });
    projectData();
    await renderApp(projectPath("keys"));

    expect(await screen.findByText("No keys yet")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Create key" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Connect a coding tool" })).not.toBeInTheDocument();
  });

  describe("for someone who may create and manage only their own keys", () => {
    const OWN = ["project.view", "models.view", "api.request", "keys.own.create", "keys.own.manage"];
    const mine = (...keys: ReturnType<typeof apiKey>[]) => {
      on("GET", "me/keys", listed(keys));
      on("GET", "me/keys/:key", ({ params }: { params: Record<string, string> }) => keys.find((k) => k.id === params.key));
      on("GET", KEYS, apiError(403, "permission_denied", "You need the right `keys.all.view` in this project."));
      on("GET", `${KEYS}/:key`, apiError(403, "permission_denied", "You need the right `keys.all.view` in this project."));
    };

    it("lists their keys in this project, without asking for anyone else's", async () => {
      signedIn({ projectRights: OWN });
      projectData();
      mine(
        apiKey(),
        apiKey({ id: "key_elsewhere", name: "other-project", project_id: "proj_other" }),
        apiKey({ id: "key_old", name: "retired", state: "archived" }),
      );
      const { user } = await renderApp(projectPath("keys"));

      const grid = await screen.findByRole("grid", { name: "Keys" });
      expect(await within(grid).findByRole("gridcell", { name: /checkout-web/ })).toBeInTheDocument();
      expect(screen.getByText("Your keys")).toBeInTheDocument();
      expect(screen.queryByText("Owner")).not.toBeInTheDocument();
      expect(screen.queryByText("other-project")).not.toBeInTheDocument();
      expect(screen.queryByText("retired")).not.toBeInTheDocument();
      expect(screen.queryByRole("combobox", { name: "Whose keys" })).not.toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Identity provider tokens" })).not.toBeInTheDocument();
      expect(within(screen.getByRole("navigation", { name: "Console" })).getByRole("link", { name: "API keys" })).toHaveAttribute("aria-current", "page");

      await user.click(screen.getByRole("tab", { name: "Archived" }));
      expect(await within(grid).findByRole("gridcell", { name: /retired/ })).toBeInTheDocument();
      expect(screen.queryByText("other-project")).not.toBeInTheDocument();
      expect(keyRequests()).toHaveLength(0);
    });

    it("opens one of their keys", async () => {
      signedIn({ projectRights: OWN });
      projectData();
      mine(apiKey());
      const { user } = await renderApp(projectPath("keys"));
      await user.click(await screen.findByRole("gridcell", { name: /checkout-web/ }));

      const sheet = await screen.findByRole("dialog", { name: "checkout-web" });
      expect(await within(sheet).findByText("Ada Okafor (you)")).toBeInTheDocument();
      expect(await screen.findByRole("button", { name: "Key actions" })).toBeInTheDocument();
      expect(requests("GET", `${KEYS}/:key`)).toHaveLength(0);
    });

    it("doesn't open their key of another project here", async () => {
      signedIn({ projectRights: OWN });
      projectData();
      mine(apiKey({ id: "key_elsewhere", name: "other-project", project_id: "proj_other" }));
      await renderApp(projectPath("keys?key=key_elsewhere"));
      expect(await screen.findByText("This key doesn't exist or was removed.")).toBeInTheDocument();
      expect(screen.queryByText("other-project")).not.toBeInTheDocument();
    });

    it("creates a key and then lists it", async () => {
      signedIn({ projectRights: OWN });
      projectData();
      mine();
      on("POST", KEYS, () => {
        mine(apiKey({ name: "mine" }));
        return { ...createdKey(), name: "mine" };
      });
      const { user } = await renderApp(projectPath("keys?create=true"));
      const dialog = await screen.findByRole("dialog", { name: "Create key" });
      await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "mine");
      await user.click(within(dialog).getByRole("button", { name: "Create key" }));
      expect(await screen.findByRole("dialog", { name: "Key created" })).toBeInTheDocument();
      expect(await screen.findByText("mine", { selector: "[role=gridcell] *" })).toBeInTheDocument();
    });

    it("shows their keys at the address of the identity provider tokens, which they may not see", async () => {
      signedIn({ projectRights: OWN });
      projectData();
      mine(apiKey());
      await renderApp(projectPath("keys?tokenEntry=all"));
      expect(await screen.findByRole("gridcell", { name: /checkout-web/ })).toBeInTheDocument();
      expect(requests("GET", "orgs/:org/projects/:project/identity-provider-tokens")).toHaveLength(0);
    });

    const asGrace = viewAsMember(
      ORG,
      { id: OTHER_USER, name: "Grace Hopper", email: "grace@example.com", state: "active" },
      memberRights({
        user_id: OTHER_USER,
        projects: [
          {
            project: { id: PROJECT, name: "Checkout assistant", avatar_url: null },
            role: { id: "role_own", kind: "custom", name: "Own keys" },
            rights: OWN.map((right) => ({ right, sources: [{ kind: "role" }] })),
            removed: [],
          },
        ],
      }),
    );

    const withKeys = (...keys: ReturnType<typeof apiKey>[]) => {
      projectData({ keys });
      on("GET", `${KEYS}/:key`, ({ params }: { params: Record<string, string> }) => keys.find((k) => k.id === params.key));
    };

    it("shows an administrator who views as them their keys, not the administrator's own", async () => {
      onTestFinished(() => setViewAs(null));
      setViewAs(asGrace);
      signedIn();
      projectData({ keys: [apiKey({ name: "graces-key", principal: { kind: "user", id: OTHER_USER } })] });
      on("GET", "me/keys", listed([apiKey({ name: "admins-key" })]));
      await renderApp(projectPath("keys"));
      expect(await screen.findByRole("gridcell", { name: /graces-key/ })).toBeInTheDocument();
      expect(screen.queryByRole("link", { name: /expires within 7 days/ })).not.toBeInTheDocument();
      expect(requests("GET", "me/keys")).toHaveLength(0);
      expect(screen.queryByText("admins-key")).not.toBeInTheDocument();
      expect(keyRequests().every((q) => q.user === OTHER_USER)).toBe(true);
    });

    it("opens only their keys for an administrator who views as them", async () => {
      onTestFinished(() => setViewAs(null));
      setViewAs(asGrace);
      signedIn();
      withKeys(
        apiKey({ id: "key_grace", name: "graces-key", principal: { kind: "user", id: OTHER_USER } }),
        apiKey({ id: "key_admin", name: "admins-key" }),
        apiKey({ id: "key_robot", name: "robots-key", principal: { kind: "service_account", id: OTHER_USER } }),
      );
      const { router } = await renderApp(projectPath("keys?key=key_grace"));
      expect(await screen.findByRole("dialog", { name: "graces-key" })).toBeInTheDocument();
      for (const key of ["key_admin", "key_robot"]) {
        await act(() => router.navigate({ href: projectPath(`keys?key=${key}`) }));
        expect(await screen.findByText("This key doesn't exist or was removed.")).toBeInTheDocument();
        expect(screen.queryByRole("dialog", { name: /admins-key|robots-key/ })).not.toBeInTheDocument();
        await act(() => router.navigate({ href: projectPath("keys") }));
        await waitFor(() => expect(screen.queryByText("This key doesn't exist or was removed.")).not.toBeInTheDocument());
      }
    });

    it("doesn't show a key the administrator opened before viewing as them", async () => {
      onTestFinished(() => setViewAs(null));
      signedIn();
      withKeys(apiKey({ id: "key_admin", name: "admins-key" }));
      await renderApp(projectPath("keys?key=key_admin"));
      expect(await screen.findByRole("dialog", { name: "admins-key" })).toBeInTheDocument();
      act(() => setViewAs(asGrace));
      await act(() => queryClient.invalidateQueries());
      expect(await screen.findByText("This key doesn't exist or was removed.")).toBeInTheDocument();
      expect(screen.queryByRole("dialog", { name: "admins-key" })).not.toBeInTheDocument();
    });
  });

  it("holds the owner picker's place while the members load, so the sort and the search never move", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    let answer: (value: unknown) => void = () => undefined;
    const late = new Promise((resolve) => (answer = resolve));
    on("GET", "orgs/:org/projects/:project/members", () => late);
    await renderApp(projectPath("keys"));
    expect(await screen.findByRole("gridcell", { name: /checkout-web/ })).toBeInTheDocument();
    const picker = screen.getByRole("combobox", { name: "Whose keys" });
    answer(listed([projectMember()]));
    await waitFor(() => expect(requests("GET", "orgs/:org/projects/:project/members")).toHaveLength(1));
    expect(screen.getByRole("combobox", { name: "Whose keys" })).toBe(picker);
  });

  it("hides the owner picker when members and service accounts can't be seen", async () => {
    signedIn({ projectRights: without("project.members.view", "service_accounts.view") });
    projectData({ keys: [apiKey({ principal: { kind: "user", id: "usr_grace" } })] });
    await renderApp(projectPath("keys"));

    expect(await screen.findByRole("gridcell", { name: /checkout-web/ })).toBeInTheDocument();
    expect(screen.queryByRole("combobox", { name: "Whose keys" })).not.toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/members")).toHaveLength(0);
    expect(requests("GET", `orgs/:org/projects/${PROJECT}/service-accounts`)).toHaveLength(0);
  });

  it("opens the create dialog from the header and from the c shortcut", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    const { user } = await renderApp(projectPath("keys"));

    await screen.findByRole("gridcell", { name: /checkout-web/ });
    await user.click(screen.getByRole("button", { name: "Create key" }));
    const dialog = await screen.findByRole("dialog", { name: /Create key/ });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(dialog).not.toBeInTheDocument());
    await user.keyboard("c");
    expect(await screen.findByRole("dialog", { name: /Create key/ })).toBeInTheDocument();
  });

  it("goes back to the active keys from the All tab", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    const { user, router } = await renderApp(projectPath("keys?scope=all"));

    await screen.findByRole("gridcell", { name: /checkout-web/ });
    await user.click(screen.getByRole("tab", { name: "Active" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    expect(screen.getByRole("tab", { name: "Active" })).toHaveAttribute("aria-selected", "true");
  });

  it("shows everyone's keys again when the owner picker is cleared", async () => {
    signedIn();
    projectData({ keys: [apiKey({ principal: { kind: "user", id: "usr_grace" } })], members: [projectMember()] });
    const { user, router } = await renderApp(projectPath("keys?owner=user:usr_grace"));

    await screen.findByRole("gridcell", { name: /checkout-web/ });
    const picker = screen.getByRole("combobox", { name: "Whose keys" });
    await user.clear(picker);
    await user.tab();
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    await waitFor(() => expect(keyRequests()).toContainEqual({ include_archived: "true", limit: "1000" }));
  });

  it("narrows the keys as you type, keeps the sort in the address and clears what matches nothing", async () => {
    signedIn();
    projectData({ keys: [apiKey(), apiKey({ id: "key_ci", name: "ci-deploy", redacted: "sk-kso-Ci9…zzzz", last_used_at: NOW })] });
    const { user, router } = await renderApp(projectPath("keys?sort=used"));
    const list = await screen.findByRole("grid", { name: "Keys" });
    expect(
      within(list)
        .getAllByRole("row")
        .map((r) => r.textContent)
        .slice(1),
    ).toEqual([expect.stringContaining("ci-deploy"), expect.stringContaining("checkout-web")]);
    expect(screen.getByRole("combobox", { name: "Sort" })).toHaveTextContent("Last used");

    await user.keyboard("/");
    const searchBox = screen.getByRole("searchbox", { name: "Search keys" });
    expect(searchBox).toHaveFocus();
    expect(
      searchBox.compareDocumentPosition(screen.getByRole("combobox", { name: "Sort" })) & Node.DOCUMENT_POSITION_FOLLOWING,
      "the search before the sort, as on the projects list",
    ).toBeTruthy();
    await user.keyboard("zzzz");
    await waitFor(() => expect(within(screen.getByRole("grid", { name: "Keys" })).getAllByRole("gridcell")).toHaveLength(1));
    await user.clear(searchBox);
    await user.type(searchBox, "nothing");
    expect(await screen.findByText("No keys match “nothing”")).toBeInTheDocument();
    expect(screen.getByText("Search by another name or the start of a key.")).toBeInTheDocument();
    await user.click(within(screen.getByRole("grid", { name: "Keys" })).getByRole("button", { name: "Clear search" }));
    expect(searchBox).toHaveValue("");
    await user.type(searchBox, "ci");
    await user.click(screen.getByRole("button", { name: "Clear search" }));
    expect(searchBox).toHaveValue("");

    await user.click(screen.getByRole("combobox", { name: "Sort" }));
    await user.click(await screen.findByRole("option", { name: "Expires soonest" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ sort: "expiry" }));
    await user.click(screen.getByRole("combobox", { name: "Sort" }));
    await user.click(await screen.findByRole("option", { name: "Name" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });
});
