import { act, cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { PortalGrantView, ProjectMcpServerView, ProjectToolView } from "~/api/generated/types";
import { ALL_ORG_RIGHTS, ALL_PROJECT_RIGHTS, ORG, signedIn, withRights } from "~/test/fixtures";
import { hoverReason, notifications } from "~/test/fixtures/org";
import {
  PORTAL_GRANTS,
  PROJECT_SERVERS,
  PROJECT_TOOLS,
  SERVERS,
  mcpServer,
  obj,
  portalGrant,
  projectServer,
  projectTool,
  toolNamed,
} from "~/test/fixtures/mcp";
import { me, projectData, projectPath } from "~/test/fixtures/project";
import { defined } from "~/test/defined";
import { apiError, noContent, on, page, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";

const post = projectTool({
  name: "create_post",
  title: "Create a post",
  annotations: obj({ destructiveHint: true, openWorldHint: true }),
  enabled: false,
  offered: false,
  calls_7d: 0,
  last_call_at: null,
});
const getMe = projectTool();
const changed = projectTool({ name: "search", state: "changed", offered: false, description: "", annotations: null, calls_7d: null, last_call_at: null });

function tools({
  list = [post, getMe],
  servers = [projectServer()],
  grants = [],
}: { list?: ProjectToolView[]; servers?: ProjectMcpServerView[]; grants?: PortalGrantView[] } = {}) {
  projectData({ members: [me()] });
  on("GET", PROJECT_TOOLS, page(list));
  on("GET", PROJECT_SERVERS, page(servers));
  on("GET", PORTAL_GRANTS, page(grants));
}

const list = () => screen.findByRole("grid", { name: "Tools" });
/** A tool's row, by the switch in it, which has its whole name. */
const rowOf = async (exposed: string) =>
  defined(
    within(await list())
      .getByRole("switch", { name: `Offer ${exposed}` })
      .closest<HTMLElement>("[role=row]"),
  );
const shownTools = async () =>
  within(await list())
    .getAllByRole("switch")
    .map((s) => s.getAttribute("aria-label")?.replace("Offer ", ""));
const head = async (server: string) => within(await list()).getByRole("button", { name: server });

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("Project › Tools", () => {
  it("counts all three tabs from the page's first frame, however late the last list arrives", async () => {
    signedIn();
    tools({ grants: [portalGrant()] });
    let answer: (value: unknown) => void = () => undefined;
    const late = new Promise((resolve) => (answer = resolve));
    on("GET", PORTAL_GRANTS, () => late);
    const drawn = renderApp(projectPath("tools"));
    await waitFor(() => expect(requests("GET", PORTAL_GRANTS)).toHaveLength(1));
    expect(screen.queryByRole("tab", { name: /Tools/ })).not.toBeInTheDocument();
    answer(page([portalGrant()]));
    await drawn;
    expect(await screen.findByRole("tab", { name: /Tools/ })).toHaveTextContent(/2$/);
    expect(screen.getByRole("tab", { name: /Servers/ })).toHaveTextContent(/1$/);
    expect(screen.getAllByRole("tab").at(-1)).toHaveTextContent(/1$/);
  });

  it("on a phone, takes a server's filter away with a tap on its chip", async () => {
    asPhone();
    signedIn();
    tools({ list: [post, getMe], servers: [projectServer()] });
    const { user, router } = await renderApp(projectPath(`tools?server=${projectServer().id}`));
    await list();
    await user.click(await screen.findByRole("button", { name: "Remove the Server filter" }));
    await waitFor(() => expect(router.state.location.search).not.toHaveProperty("server"));
  });

  it("on a phone, keeps a server's name in its group header, and its state only when it needs a sign-in", async () => {
    asPhone();
    signedIn();
    const issue = projectTool({
      name: "create_issue",
      id: "tool_issue",
      server: "mcp_linear",
      server_handle: "linear",
      server_name: "Linear",
      exposed_name: "linear__create_issue",
    });
    tools({
      list: [post, getMe, issue],
      servers: [projectServer(), projectServer({ id: "mcp_linear", name: "Linear", handle: "linear", connected: false })],
    });
    await renderApp(projectPath("tools"));
    const grid = await list();
    expect(await head("X")).toBeInTheDocument();
    expect(within(grid).queryByText("Connected")).not.toBeInTheDocument();
    expect(within(grid).getByRole("link", { name: "Signed out" })).toHaveAttribute("href", `/orgs/${ORG}/mcp-servers?server=mcp_linear`);
    // Its calls are one press away; a phone's row has no room for a figure that isn't what one came for.
    expect(within(grid).queryByText(/calls in 7 days/)).not.toBeInTheDocument();
  });

  it("says what each tool does, its name without the server's prefix, how often it was called and whether it is on", async () => {
    signedIn();
    tools({ list: [post, getMe, changed, projectTool({ name: "old", state: "removed" })] });
    on("PATCH", PROJECT_TOOLS, page([]));
    const { user } = await renderApp(projectPath("tools"));
    const grid = await list();
    for (const name of ["What it does", "Name", "Calls, 7 days", "On"]) expect(within(grid).getByRole("columnheader", { name })).toBeInTheDocument();
    // A server that needs nothing says nothing; how it signs in stands on the Servers tab.
    expect(within(grid).queryByText("Connected")).not.toBeInTheDocument();
    const row = await rowOf("x__create_post");
    // The first sentence of its description in every row, also where the server gives a title.
    expect(row).toHaveTextContent(/^The create_post toolDestructivecreate_post0 calls in 7 days$/);
    expect(await rowOf("x__get_me")).toHaveTextContent(/^The get_me toolget_me3 calls in 7 days$/);
    // A tool without a word goes by its name, once.
    expect(await rowOf("x__search")).toHaveTextContent(/^searchWaits for review0 calls in 7 days$/);
    expect(within(row).getByRole("switch")).not.toBeChecked();
    expect(await shownTools()).toEqual(["x__create_post", "x__get_me", "x__search"]);
    await user.click(within(row).getByRole("switch"));
    expect(await notifications().findByText("x__create_post is on")).toBeInTheDocument();
    expect(requests("PATCH", PROJECT_TOOLS)[0]?.body).toEqual({ tools: [{ id: "tool_create_post", enabled: true }] });
    await user.click(within(await rowOf("x__get_me")).getByRole("switch"));
    expect(await notifications().findByText("x__get_me is off")).toBeInTheDocument();
  });

  it("shows a tool that waits for review as held, not on, and says what it goes back to", async () => {
    signedIn();
    const heldOff = projectTool({ name: "held_off", state: "changed", enabled: false, offered: false });
    tools({ list: [changed, heldOff] });
    on("PATCH", PROJECT_TOOLS, page([]));
    const { user } = await renderApp(projectPath("tools"));
    await list();
    await hoverReason(user, within(await rowOf("x__held_off")).getByRole("switch"), "Waits for review; it stays off until you turn it on after that");
    const held = within(await rowOf("x__search")).getByRole("switch");
    expect(held).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, held, "Waits for review; it goes back on once the change is approved");
    // Nothing of it is offered now, so nothing is counted as on.
    expect(within(await list()).getByText("0 of 2 on")).toBeInTheDocument();
    await user.click(within(await rowOf("x__search")).getByText("search"));
    const sheet = await screen.findByRole("dialog", { name: toolNamed("x__search") });
    expect(within(sheet).getByText("Nobody can call it until an admin approves the change; then the portal offers it again.")).toBeInTheDocument();
    expect(within(sheet).queryByRole("switch")).not.toBeInTheDocument();
  });

  it("has no column of calls where request logs are off", async () => {
    signedIn();
    const uncounted = { calls_7d: null, last_call_at: null };
    tools({ list: [projectTool(uncounted)], servers: [projectServer(uncounted)] });
    await renderApp(projectPath("tools"));
    const grid = await list();
    expect(within(grid).queryByRole("columnheader", { name: "Calls, 7 days" })).not.toBeInTheDocument();
    expect(within(grid).queryByText(/calls in 7 days/)).not.toBeInTheDocument();
  });

  it("turns every tool of a server on or off from its head, a held one only off, and takes it back as it was", async () => {
    signedIn();
    const third = projectTool({ name: "like_post", enabled: false, offered: false });
    tools({ list: [post, getMe, changed, third] });
    on("PATCH", PROJECT_TOOLS, page([]));
    const { user } = await renderApp(projectPath("tools"));
    const choose = async (item: string) => {
      await user.click(within(await list()).getByRole("button", { name: "1 of 2 on: every tool of X" }));
      await user.click(await screen.findByRole("menuitem", { name: item }));
    };
    await choose("Turn all on");
    expect(await notifications().findByText("2 tools of X on")).toBeInTheDocument();
    const both = (enabled: boolean) => ({
      tools: [
        { id: "tool_create_post", enabled },
        { id: "tool_like_post", enabled },
      ],
    });
    expect(requests("PATCH", PROJECT_TOOLS)[0]?.body).toEqual(both(true));
    await user.click(notifications().getByRole("button", { name: "Undo" }));
    // Only what was switched goes back: the tool that was on before stays on.
    await waitFor(() => expect(requests("PATCH", PROJECT_TOOLS)[1]?.body).toEqual(both(false)));
    await choose("Turn all off");
    await waitFor(() =>
      expect(requests("PATCH", PROJECT_TOOLS)[2]?.body).toEqual({
        tools: [
          { id: "tool_get_me", enabled: false },
          { id: "tool_search", enabled: false },
        ],
      }),
    );
  });

  it("goes by the server's answer for the next press, and keeps only the server busy whose tools are switched", async () => {
    signedIn();
    const other = projectTool({ name: "note", server: "mcp_y", server_handle: "y", server_name: "Y", exposed_name: "y__note" });
    let now = [getMe, projectTool({ name: "like_post" }), other];
    tools({ list: now, servers: [projectServer(), projectServer({ id: "mcp_y", name: "Y", handle: "y" })] });
    let answer: () => void = () => undefined;
    on("PATCH", PROJECT_TOOLS, ({ body }: { body: { tools: { id: string; enabled: boolean }[] } }) => {
      now = now.map((x) => {
        const to = body.tools.find((b) => b.id === x.id)?.enabled ?? x.enabled;
        return { ...x, enabled: to, offered: to };
      });
      return new Promise((resolve) => (answer = () => resolve(page(now))));
    });
    const { user } = await renderApp(projectPath("tools"));
    await rowOf("x__get_me");
    // The list never comes again here: only the answer says what is on.
    on("GET", PROJECT_TOOLS, () => new Promise(() => undefined));
    const all = async (of: string) => within(await list()).getByRole("button", { name: new RegExp(`every tool of ${of}$`) });
    await user.click(within(await rowOf("x__get_me")).getByRole("switch"));
    await waitFor(async () => expect(await all("X")).toHaveAttribute("aria-busy", "true"));
    expect(await all("Y")).not.toHaveAttribute("aria-busy", "true");
    act(() => answer());
    await waitFor(async () => expect(await all("X")).toHaveAccessibleName("1 of 2 on: every tool of X"));
    await user.click(await all("X"));
    await user.click(await screen.findByRole("menuitem", { name: "Turn all off" }));
    await waitFor(() => expect(requests("PATCH", PROJECT_TOOLS)[1]?.body).toEqual({ tools: [{ id: "tool_like_post", enabled: false }] }));
    act(() => answer());
    await user.click(await notifications().findByRole("button", { name: "Undo" }));
    await waitFor(() => expect(requests("PATCH", PROJECT_TOOLS)[2]?.body).toEqual({ tools: [{ id: "tool_like_post", enabled: true }] }));
    act(() => answer());
  });

  it("speaks of the tools it shows while a filter hides some of a server's", async () => {
    signedIn();
    tools({ list: [post, getMe], servers: [projectServer()] });
    on("PATCH", PROJECT_TOOLS, page([]));
    const { user } = await renderApp(projectPath("tools?hint=destructive"));
    await user.click(within(await list()).getByRole("button", { name: /every tool of X/ }));
    expect(await screen.findByRole("menuitem", { name: "Turn off the 1 shown" })).toHaveAttribute("aria-disabled", "true");
    await user.click(screen.getByRole("menuitem", { name: "Turn on the 1 shown" }));
    await waitFor(() => expect(requests("PATCH", PROJECT_TOOLS)[0]?.body).toEqual({ tools: [{ id: "tool_create_post", enabled: true }] }));
  });

  it("shows someone who may not manage tools the same page, without a control for all of them", async () => {
    signedIn({ projectRights: ALL_PROJECT_RIGHTS.filter((r) => r !== "tools.manage") });
    tools();
    await renderApp(projectPath("tools"));
    const grid = await list();
    expect(within(grid).getByText("1 of 2 on")).toBeInTheDocument();
    expect(within(grid).queryByRole("button", { name: /every tool of/ })).toBeNull();
    expect(await shownTools()).toHaveLength(2);
  });

  describe("what a server needs", () => {
    const servers = [projectServer({ connected: false, status: "signed_out", tools_held: 2 })];

    it("leads to the organization's page of the server for who may do it", async () => {
      signedIn();
      tools({ servers });
      await renderApp(projectPath("tools"));
      const grid = await list();
      for (const name of ["Signed out", "2 wait for review"])
        expect(within(grid).getByRole("link", { name })).toHaveAttribute("href", `/orgs/${ORG}/mcp-servers?server=mcp_x`);
    });

    it("is a word with the reason for everybody else", async () => {
      withRights(ALL_ORG_RIGHTS.filter((r) => r !== "mcp_servers.manage"));
      tools({ servers });
      await renderApp(projectPath("tools"));
      const grid = await list();
      expect(within(grid).queryByRole("link")).not.toBeInTheDocument();
      expect(within(grid).getByText("Signed out")).toHaveAccessibleDescription(/You need Manage MCP servers/);
    });

    it("says that a server refused its key, though the connection still counts as made", async () => {
      signedIn();
      tools({ servers: [projectServer({ auth_method: "header", connected: true, status: "signed_out" })] });
      await renderApp(projectPath("tools"));
      expect(within(await list()).getByRole("link", { name: "Signed out" })).toBeInTheDocument();
    });

    it("says nothing about one person's sign-in where each person signs in", async () => {
      signedIn();
      tools({ servers: [projectServer({ credential_mode: "per_user", status: "signed_out" })] });
      await renderApp(projectPath("tools"));
      expect(within(await list()).queryByRole("link")).not.toBeInTheDocument();
    });

    it("says that a server can't be reached", async () => {
      signedIn();
      tools({ servers: [projectServer({ status: "unreachable" })] });
      await renderApp(projectPath("tools"));
      expect(within(await list()).getByRole("link", { name: "Unreachable" })).toBeInTheDocument();
    });
  });

  describe("folding", () => {
    const many = (server: string, count: number) =>
      Array.from({ length: count }, (_, i) =>
        projectTool({
          name: `t${i}`,
          id: `tool_${server}_${i}`,
          server: `mcp_${server}`,
          server_handle: server,
          server_name: server,
          exposed_name: `${server}__t${i}`,
        }),
      );
    const server = (name: string, more = {}) => projectServer({ id: `mcp_${name}`, name, handle: name, ...more });
    const open = async () =>
      within(await list())
        .getAllByRole("button", { expanded: true })
        .map((b) => document.getElementById(b.getAttribute("aria-labelledby") ?? "")?.textContent);

    it("shows every tool of a few, wherever the head is pressed to fold them, and remembers it in this browser", async () => {
      signedIn();
      tools({ list: [...many("alpha", 2), ...many("bravo", 2)], servers: [server("alpha"), server("bravo")] });
      const first = await renderApp(projectPath("tools"));
      expect(await open()).toEqual(["alpha", "bravo"]);
      await first.user.click(await head("alpha"));
      expect(await open()).toEqual(["bravo"]);
      expect(await shownTools()).toEqual(["bravo__t0", "bravo__t1"]);
      first.unmount();
      await renderApp(projectPath("tools"));
      expect(await open()).toEqual(["bravo"]);
    });

    it("starts folded with many tools, but for a server that needs someone, and a search opens what it finds", async () => {
      signedIn();
      tools({
        list: [...many("alpha", 20), ...many("bravo", 19), ...many("charlie", 1)],
        servers: [server("alpha"), server("bravo"), server("charlie", { connected: false })],
      });
      const { user } = await renderApp(projectPath("tools"));
      expect(await open()).toEqual(["charlie"]);
      const search = screen.getByRole("searchbox", { name: "Search tools" });
      await user.type(search, "__t18");
      expect(await shownTools()).toEqual(["alpha__t18", "bravo__t18"]);
      await user.click(await head("alpha"));
      expect(await shownTools()).toEqual(["bravo__t18"]);
      await user.clear(search);
      // What was folded in the search was folded for the search.
      expect(await open()).toEqual(["charlie"]);
      expect(window.localStorage.getItem("kaeso:tool-folds")).toBeNull();
    });

    it("never folds the one server there is", async () => {
      signedIn();
      tools({ list: many("alpha", 45), servers: [server("alpha")] });
      await renderApp(projectPath("tools"));
      expect(await open()).toEqual(["alpha"]);
    });
  });

  it("searches and filters tools by server, state and hint", async () => {
    signedIn();
    tools({ list: [post, getMe, changed] });
    const { user } = await renderApp(projectPath("tools?server=mcp_x&state=on&hint=read_only"));
    expect(await shownTools()).toEqual(["x__get_me"]);
    for (const [filter, everything] of [
      ["State", "Any state"],
      ["Effect", "Any effect"],
      ["Server", "Every server"],
    ] as const) {
      await user.click(screen.getByRole("combobox", { name: filter }));
      await user.click(await screen.findByRole("option", { name: everything }));
      await waitFor(() => expect(screen.getByRole("combobox", { name: filter })).toHaveTextContent(everything));
    }
    await waitFor(() => expect(window.location.search).toBe(""));
    for (const [words, found] of [
      ["x__create", ["x__create_post"]],
      ["Create a post", ["x__create_post"]],
      ["the get_me", ["x__get_me"]],
    ] as const) {
      await user.clear(screen.getByRole("searchbox", { name: "Search tools" }));
      await user.type(screen.getByRole("searchbox", { name: "Search tools" }), words);
      expect(await shownTools()).toEqual(found);
    }
    await user.type(screen.getByRole("searchbox", { name: "Search tools" }), "nothing like it");
    expect(await screen.findByText("No tools match these filters")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Clear search" }));
    await waitFor(async () => expect(await shownTools()).toContain("x__create_post"));
    await user.type(screen.getByRole("searchbox", { name: "Search tools" }), "nothing like it");
    await user.click(screen.getByRole("button", { name: "Clear filters" }));
    await waitFor(async () => expect(await shownTools()).toContain("x__create_post"));
  });

  it("names a server from the address that the project no longer uses by its id, and clears the filter", async () => {
    signedIn();
    tools();
    const { user } = await renderApp(projectPath("tools?server=mcp_gone"));
    expect(await screen.findByText("No tools match these filters")).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Server" })).toHaveTextContent("mcp_gone");
    await user.click(screen.getByRole("button", { name: "Clear filters" }));
    await waitFor(async () => expect(await shownTools()).toContain("x__create_post"));
  });

  it("filters by what one chooses", async () => {
    signedIn();
    tools({ list: [post, getMe, changed] });
    const { user } = await renderApp(projectPath("tools"));
    await list();
    for (const [filter, option, param] of [
      ["Server", "X", "server=mcp_x"],
      ["State", "Waits for review", "state=changed"],
      ["Effect", "Destructive", "hint=destructive"],
    ] as const) {
      await user.click(screen.getByRole("combobox", { name: filter }));
      await user.click(await screen.findByRole("option", { name: option }));
      await waitFor(() => expect(window.location.search).toContain(param));
    }
    expect(await screen.findByText("No tools match these filters")).toBeInTheDocument();
  });

  it("says the tools couldn't load when the project's servers didn't, and loads both again", async () => {
    signedIn();
    tools({ list: [] });
    on("GET", PROJECT_SERVERS, apiError(503, "unavailable", "Kaeso can't reach its database right now; try again shortly."));
    const { user } = await renderApp(projectPath("tools"));
    const failed = await screen.findByRole("heading", { name: "The tools couldn't load" });
    const alert = failed.closest("[role=alert]") as HTMLElement;
    expect(alert).toHaveTextContent("Kaeso can't reach its database right now; try again shortly.");
    on("GET", PROJECT_SERVERS, page([projectServer()]));
    await user.click(within(alert).getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("heading", { name: "No tools yet" })).toBeInTheDocument();
  });

  it("explains a project without tools, with no filters to narrow nothing down", async () => {
    signedIn();
    tools({ list: [], servers: [] });
    const { user } = await renderApp(`${projectPath("tools")}?state=on`);
    expect(await screen.findByRole("heading", { name: "No tools yet" })).toBeInTheDocument();
    expect(screen.getByText("Use one of your organization's MCP servers to offer its tools here.")).toBeInTheDocument();
    expect(screen.queryByRole("toolbar", { name: "Filter tools" })).not.toBeInTheDocument();
    expect(screen.queryByRole("searchbox", { name: "Search tools" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Clear filters" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Use a server" }));
    await waitFor(() => expect(window.location.search).toContain("tab=servers"));
    expect(await screen.findByText("No servers yet")).toBeInTheDocument();
  });

  it("says when tools or servers couldn't load", async () => {
    signedIn();
    projectData({ members: [me()] });
    on("GET", PROJECT_TOOLS, apiError(403, "permission_denied", "You can't see these tools."));
    on("GET", PROJECT_SERVERS, apiError(403, "permission_denied", "You can't see these servers."));
    on("GET", PORTAL_GRANTS, page([]));
    const { user } = await renderApp(projectPath("tools"));
    expect(await screen.findByText("The tools couldn't load")).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: /^Servers/ }));
    expect(await screen.findByText("The servers couldn't load")).toBeInTheDocument();
  });

  it("names the right that switching tools needs", async () => {
    signedIn({ projectRights: ALL_PROJECT_RIGHTS.filter((r) => r !== "tools.manage") });
    tools();
    const { user } = await renderApp(projectPath("tools"));
    await hoverReason(user, within(await rowOf("x__get_me")).getByRole("switch"), /Manage tools/);
  });

  it("opens a tool with what it takes, what its server claims, its calls and the whole description", async () => {
    signedIn();
    const described = {
      ...post,
      server_name: "Northwind X posts",
      description: "Posts a message to X. Counts against the daily limit.\n\nArgs:\n    text: What to post\n    when: Not in the schema",
      input_schema: obj({
        type: "object",
        required: ["text"],
        properties: { audience: { type: "string", enum: ["all", "friends"], default: "all" }, text: { type: "string" } },
      }),
    };
    tools({ list: [described, getMe, changed] });
    on("PATCH", PROJECT_TOOLS, page([]));
    const { user } = await renderApp(projectPath("tools"));
    await user.click(within(await list()).getByText("Posts a message to X"));
    const sheet = await screen.findByRole("dialog", { name: toolNamed("x__create_post") });
    // One line says the whole name; copying it takes all of it.
    expect(within(sheet).getByRole("heading", { level: 2, name: toolNamed("x__create_post") })).toHaveTextContent("x__create_post");
    expect(within(sheet).getByRole("button", { name: "Copy the tool's name" })).toBeInTheDocument();
    expect(within(sheet).getByText("Northwind X posts")).not.toHaveClass("mono");
    const takes = within(within(sheet).getByRole("list", { name: "What it takes" })).getAllByRole("listitem");
    expect(takes.map((li) => li.textContent)).toEqual(["texttextRequiredWhat to post", "audienceone of theseDefault allallfriends"]);
    expect(within(sheet).getByRole("button", { name: /Input schema/ })).toHaveAttribute("aria-expanded", "false");
    expect(within(sheet).getByText("It can delete or overwrite things.")).toBeInTheDocument();
    expect(within(sheet).getByText("It reaches beyond the server, such as to the web.")).toBeInTheDocument();
    expect(within(sheet).getByText("Calls in 7 days")).toBeInTheDocument();
    expect(within(sheet).getByText("Never")).toBeInTheDocument();
    expect(within(sheet).getByText(/Counts against the daily limit/).textContent).toBe(described.description);
    expect(within(sheet).getByText("Nobody can call it now.")).toBeInTheDocument();
    expect(within(sheet).getByRole("link", { name: "See its calls" })).toHaveAttribute("href", expect.stringContaining("call_tool=x__create_post"));
    await user.click(within(sheet).getByRole("switch", { name: "Offered in this project" }));
    await waitFor(() => expect(requests("PATCH", PROJECT_TOOLS)[0]?.body).toEqual({ tools: [{ id: "tool_create_post", enabled: true }] }));
    await user.keyboard("{Escape}");
    await waitFor(() => expect(window.location.search).not.toContain("tool="));
    await user.click(within(await list()).getByText("The get_me tool"));
    const second = await screen.findByRole("dialog", { name: toolNamed("x__get_me") });
    expect(within(second).getByText("For everyone with the right to use tools, unless their tool access leaves it out.")).toBeInTheDocument();
    expect(within(second).getByText("Nothing: it is called without any values.")).toBeInTheDocument();
  });

  it.each([null, "broken", { anyOf: [{ required: ["a"] }, 3] }, { properties: { a: { anyOf: "x" }, b: null } }])(
    "opens a tool whose schema is %j",
    async (schema) => {
      signedIn();
      tools({ list: [{ ...getMe, input_schema: schema as never, calls_7d: null }] });
      await renderApp(projectPath("tools?tool=tool_get_me"));
      const sheet = await screen.findByRole("dialog", { name: toolNamed("x__get_me") });
      expect(within(sheet).getByRole("heading", { name: "What it takes" })).toBeInTheDocument();
      expect(within(sheet).getByRole("button", { name: /Input schema/ })).toBeInTheDocument();
      expect(within(sheet).queryByText("Calls in 7 days")).not.toBeInTheDocument();
    },
  );

  it("sends people who may review to a changed tool's server", async () => {
    signedIn();
    tools({ list: [changed] });
    await renderApp(projectPath("tools?tool=tool_search"));
    const sheet = await screen.findByRole("dialog", { name: toolNamed("x__search") });
    expect(within(sheet).getByText("X changed this tool")).toBeInTheDocument();
    expect(within(sheet).getByRole("link", { name: "Review the change" })).toHaveAttribute("href", expect.stringContaining("/mcp-servers?server=mcp_x"));
  });

  it("says in the tool's sheet that its server is signed out, with the way there for who may go", async () => {
    signedIn();
    tools({ list: [getMe], servers: [projectServer({ connected: false, status: "signed_out" })] });
    await renderApp(projectPath("tools?tool=tool_get_me"));
    const sheet = await screen.findByRole("dialog", { name: toolNamed("x__get_me") });
    expect(await within(sheet).findByText("X is signed out")).toBeInTheDocument();
    expect(within(sheet).getByRole("link", { name: "Open the server" })).toHaveAttribute("href", expect.stringContaining("/mcp-servers?server=mcp_x"));
    // Its description is one sentence, which stands at the top already.
    expect(within(sheet).queryByText("Whole description")).not.toBeInTheDocument();
  });

  it("explains a changed tool to people who can't review it", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "mcp_servers.view" && r !== "mcp_servers.manage"));
    tools({ list: [changed] });
    await renderApp(projectPath("tools?tool=tool_search"));
    const sheet = await screen.findByRole("dialog", { name: toolNamed("x__search") });
    expect(within(sheet).getByText("Nobody can call it until an admin approves the change; then the portal offers it again.")).toBeInTheDocument();
    expect(within(sheet).queryByRole("link", { name: "Review the change" })).not.toBeInTheDocument();
  });

  it("says that a changed tool stays off after the review when it was off before", async () => {
    signedIn();
    tools({ list: [{ ...changed, enabled: false }] });
    await renderApp(projectPath("tools?tool=tool_search"));
    const sheet = await screen.findByRole("dialog", { name: toolNamed("x__search") });
    expect(within(sheet).getByText(/it stays off after that until you turn it on/)).toBeInTheDocument();
  });

  it("shows a tool to someone who may manage neither it nor its server, with the reason at the switch and no way to the server", async () => {
    withRights(
      ALL_ORG_RIGHTS.filter((r) => r !== "mcp_servers.manage"),
      { projectRights: ALL_PROJECT_RIGHTS.filter((r) => r !== "tools.manage") },
    );
    tools({ list: [{ ...post, enabled: true, offered: true }], servers: [projectServer({ connected: false, status: "signed_out" })] });
    await renderApp(projectPath("tools?tool=tool_create_post"));
    const sheet = await screen.findByRole("dialog", { name: toolNamed("x__create_post") });
    expect(within(sheet).getByText("X is signed out")).toBeInTheDocument();
    expect(within(sheet).queryByRole("link", { name: "Open the server" })).not.toBeInTheDocument();
    expect(within(sheet).getByRole("switch", { name: /Offered in this project/ })).toHaveAttribute("aria-disabled", "true");
  });

  it("says when an opened tool is gone", async () => {
    signedIn();
    tools();
    await renderApp(projectPath("tools?tool=tool_gone"));
    expect(await screen.findByText("This tool isn't in the project anymore.")).toBeInTheDocument();
  });
});

describe("Project › Tools › Servers", () => {
  it("has one button beside its title, for the tab whose work it is", async () => {
    asPhone();
    signedIn();
    tools();
    on("GET", SERVERS, page([mcpServer()]));
    const { user } = await renderApp(projectPath("tools"));
    await list();
    expect(screen.queryByRole("button", { name: "Use a server" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: /Servers/ }));
    await user.click(await screen.findByRole("button", { name: "Use a server" }));
    expect(await screen.findByRole("dialog", { name: "Use a server" })).toBeInTheDocument();
  });

  it("on a phone, offers no button for a server to who can't choose one", async () => {
    asPhone();
    signedIn({ projectRights: ALL_PROJECT_RIGHTS.filter((r) => r !== "tools.manage") });
    tools();
    await renderApp(projectPath("tools?tab=servers"));
    await screen.findByRole("grid", { name: /Servers/ });
    expect(screen.queryByRole("button", { name: "Use a server" })).toBeNull();
  });

  it("on a phone, narrows the tools behind one button and lists what is set under the bar", async () => {
    asPhone();
    signedIn();
    tools({ list: [post, getMe, changed] });
    const { user, router } = await renderApp(projectPath("tools"));
    await list();
    await user.click(screen.getByRole("button", { name: "Filters" }));
    const sheet = await screen.findByRole("dialog", { name: "Filters" });
    for (const [field, option] of [
      ["Server", "X"],
      ["State", "Off"],
      ["Effect", "Destructive"],
    ] as const) {
      await user.click(within(sheet).getByRole("combobox", { name: field }));
      await user.click(await screen.findByRole("option", { name: option }));
    }
    await waitFor(() => expect(router.state.location.search).toEqual({ server: "mcp_x", state: "off", hint: "destructive" }));
    await user.click(within(sheet).getByRole("combobox", { name: "Server" }));
    await user.click(await screen.findByRole("option", { name: "Every server" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ state: "off", hint: "destructive" }));
    await user.keyboard("{Escape}");
    for (const name of ["State", "Effect"]) await user.click(await screen.findByRole("button", { name: `Remove the ${name} filter` }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
  });

  it("lists the servers the project uses and adds one from the organization", async () => {
    signedIn();
    tools({
      servers: [
        projectServer(),
        projectServer({ id: "mcp_docs", name: "Docs", auth_method: "none", tools: 0, tools_on: 0, calls_7d: null, last_call_at: null }),
      ],
    });
    on(
      "GET",
      SERVERS,
      page([mcpServer(), mcpServer({ id: "mcp_docs", name: "Docs" }), mcpServer({ id: "mcp_github", name: "GitHub", url: "https://api.github.example/mcp" })]),
    );
    on("PUT", PROJECT_SERVERS, ({ body }: { body: { servers: string[] } }) =>
      page(body.servers.map((id) => projectServer({ id, name: id === "mcp_github" ? "GitHub" : id }))),
    );
    const { user } = await renderApp(projectPath("tools?tab=servers"));
    const grid = await screen.findByRole("grid", { name: "Servers" });
    const x = within(grid).getByRole("row", { name: /^X/ });
    expect(x).toHaveTextContent("mcp.x.example");
    expect(x).toHaveTextContent("Connected");
    expect(x).toHaveTextContent("4 calls in 7 days");
    expect(x).toHaveTextContent("1 of 2 on");
    expect(within(grid).getByRole("row", { name: /^Docs/ })).toHaveTextContent("No sign-in");
    await user.click(screen.getByRole("button", { name: "Use a server" }));
    await waitFor(() => expect(screen.getByRole("combobox", { name: "Find a server" })).toHaveFocus());
    const found = await screen.findByRole("option", { name: /GitHub/ });
    expect(found).toHaveTextContent("api.github.example");
    expect(screen.queryByRole("option", { name: /^X/ })).not.toBeInTheDocument();
    await user.keyboard("api.github{Enter}");
    expect(await notifications().findByText("GitHub is in use; turn its tools on")).toBeInTheDocument();
    expect(requests("PUT", PROJECT_SERVERS)[0]?.body).toEqual({ servers: ["mcp_x", "mcp_docs", "mcp_github"] });
    await user.click(within(screen.getByRole("grid", { name: "Servers" })).getByText("Docs"));
    // A server's row leads to its tools.
    await waitFor(() => expect(window.location.search).toBe("?server=mcp_docs"));
  });

  it("offers the first server in the empty list, and the focus follows its button to the bar", async () => {
    signedIn();
    tools({ list: [], servers: [] });
    on("GET", SERVERS, page([mcpServer()]));
    const { user } = await renderApp(projectPath("tools?tab=servers"));
    const first = within(await screen.findByRole("gridcell")).getByRole("button", { name: "Use a server" });
    expect(screen.getAllByRole("button", { name: "Use a server" })).toEqual([first]);
    expect(screen.queryByRole("toolbar", { name: "Servers" }), "nothing to sort").not.toBeInTheDocument();
    on("PUT", PROJECT_SERVERS, () => {
      on("GET", PROJECT_SERVERS, page([projectServer()]));
      return page([projectServer()]);
    });
    await user.click(first);
    await user.click(await screen.findByRole("option"));
    expect(await screen.findByRole("toolbar", { name: "Servers" })).toBeInTheDocument();
    expect(first).not.toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("button", { name: "Use a server" })).toHaveFocus());
  });

  it("sorts the servers by name, calls, last use or tools on", async () => {
    signedIn();
    tools({
      servers: [
        projectServer({ id: "mcp_b", name: "Bravo", tools: 4, tools_on: 1, calls_7d: 9, last_call_at: "2026-10-14T11:00:00Z" }),
        projectServer({ id: "mcp_a", name: "Alpha", tools: 3, tools_on: 1, calls_7d: 9, last_call_at: "2026-10-14T11:00:00Z" }),
        projectServer({ id: "mcp_c", name: "Charlie", tools: 0, tools_on: 0, calls_7d: null, last_call_at: null }),
        projectServer({ id: "mcp_d", name: "Delta", tools: 3, tools_on: 1, calls_7d: 0, last_call_at: "2026-10-01T11:00:00Z" }),
      ],
    });
    const { user } = await renderApp(projectPath("tools?tab=servers"));
    const names = () =>
      within(screen.getByRole("grid", { name: "Servers" }))
        .getAllByRole("row")
        .slice(1)
        .map((r) => r.textContent?.match(/Alpha|Bravo|Charlie|Delta/)?.[0]);
    await screen.findByRole("grid", { name: "Servers" });
    expect(names()).toEqual(["Alpha", "Bravo", "Charlie", "Delta"]);
    const sort = screen.getByRole("combobox", { name: "Sort" });
    await user.click(sort);
    await user.click(await screen.findByRole("option", { name: "Calls in 7 days" }));
    await waitFor(() => expect(window.location.search).toContain("sort=calls"));
    expect(names()).toEqual(["Alpha", "Bravo", "Delta", "Charlie"]);
    await user.click(sort);
    await user.click(await screen.findByRole("option", { name: "Tools on" }));
    await waitFor(() => expect(names()).toEqual(["Bravo", "Alpha", "Delta", "Charlie"]));
    await user.click(sort);
    await user.click(await screen.findByRole("option", { name: "Last used" }));
    await waitFor(() => expect(window.location.search).toContain("sort=used"));
    expect(names()).toEqual(["Alpha", "Bravo", "Delta", "Charlie"]);
    await user.click(sort);
    await user.click(await screen.findByRole("option", { name: "Name" }));
    await waitFor(() => expect(window.location.search).not.toContain("sort="));
  });

  it("says where a server answers when nothing is known of its calls, and on a phone what it needs instead", async () => {
    signedIn();
    const servers = [
      projectServer({ calls_7d: null, last_call_at: null }),
      projectServer({ id: "mcp_y", name: "Notes", connected: false, calls_7d: 0, last_call_at: null }),
    ];
    tools({ servers });
    await renderApp(projectPath("tools?tab=servers"));
    expect(within(await screen.findByRole("grid", { name: "Servers" })).getByText("mcp.x.example")).toBeInTheDocument();
    expect(screen.getByText("mcp.x.example · not used in 7 days")).toBeInTheDocument();
    cleanup();
    asPhone();
    await renderApp(projectPath("tools?tab=servers"));
    const row = within(await screen.findByRole("grid", { name: "Servers" }))
      .getByText("Notes")
      .closest("[role=row]");
    expect(row).toHaveTextContent("Signed out");
    expect(row).not.toHaveTextContent("mcp.x.example");
  });

  it("stops using a server", async () => {
    signedIn();
    tools({ servers: [projectServer(), projectServer({ id: "mcp_docs", name: "Docs" })] });
    on("PUT", PROJECT_SERVERS, page([]));
    const { user } = await renderApp(projectPath("tools?tab=servers"));
    await user.click(await screen.findByRole("button", { name: "Actions for X" }));
    await user.click(await screen.findByRole("menuitem", { name: "Stop using" }));
    const alert = await screen.findByRole("alertdialog", { name: "Stop using server?" });
    await user.click(within(alert).getByRole("button", { name: "Stop using" }));
    expect(await notifications().findByText("X isn't used anymore")).toBeInTheDocument();
    expect(requests("PUT", PROJECT_SERVERS)[0]?.body).toEqual({ servers: ["mcp_docs"] });
  });

  it("closes the confirmation when stopping fails", async () => {
    signedIn();
    tools();
    on("PUT", PROJECT_SERVERS, apiError(409, "conflict", "The project is archived; its tools cannot change."));
    const { user } = await renderApp(projectPath("tools?tab=servers"));
    await user.click(await screen.findByRole("button", { name: "Actions for X" }));
    await user.click(await screen.findByRole("menuitem", { name: "Stop using" }));
    await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Stop using" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
  });

  it("names the rights that using a server needs", async () => {
    withRights(
      ALL_ORG_RIGHTS.filter((r) => r !== "mcp_servers.view" && r !== "mcp_servers.manage"),
      { projectRights: ALL_PROJECT_RIGHTS },
    );
    tools({ servers: [] });
    const { user } = await renderApp(projectPath("tools?tab=servers"));
    await hoverReason(user, await screen.findByRole("button", { name: "Use a server" }), /View MCP servers/);
  });

  it("offers no using a server without the right to manage tools", async () => {
    signedIn({ projectRights: ALL_PROJECT_RIGHTS.filter((r) => r !== "tools.manage") });
    tools();
    await renderApp(projectPath("tools?tab=servers"));
    await screen.findByRole("grid", { name: "Servers" });
    expect(screen.queryByRole("button", { name: "Use a server" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Actions for X" })).not.toBeInTheDocument();
  });
});

describe("Project › Tools › Connect", () => {
  it("shows the portal address, how to add it to each client, and connected clients", async () => {
    signedIn();
    tools({
      grants: [
        portalGrant(),
        portalGrant({ id: "pgr_cursor", client_name: "Cursor", redirect_uri: "http://127.0.0.1:5173/callback", last_used_at: "2026-10-15T11:30:00Z" }),
      ],
    });
    on("DELETE", `${PORTAL_GRANTS}/:grant`, noContent);
    const { user } = await renderApp(projectPath("tools"));
    await user.click(await screen.findByRole("tab", { name: /^Connect/ }));
    expect(await screen.findByText(`${window.location.origin}/mcp/proj_checkout`)).toBeInTheDocument();
    for (const [client, text] of [
      ["Claude", "In Claude, open Settings › Connectors, choose Add custom connector and paste the portal address."],
      ["ChatGPT", "In ChatGPT, open Settings › Apps & Connectors, create a connector and paste the portal address."],
      ["Grok Build", "Grok Build (formerly Cursor) adds the server and asks you to sign in in its MCP settings."],
      ["GitHub Copilot", "Add to VS Code"],
    ] as const) {
      await user.click(screen.getByRole("button", { name: `Add to ${client}` }));
      const dialog = await screen.findByRole("dialog", { name: `Add this portal to ${client}` });
      expect(within(dialog).getByText(text)).toBeInTheDocument();
      await user.click(within(dialog).getAllByRole("button", { name: "Close" }).at(-1) as HTMLElement);
      await waitFor(() => expect(screen.queryByRole("dialog", { name: `Add this portal to ${client}` })).not.toBeInTheDocument());
    }
    await user.click(screen.getByRole("button", { name: "Add to Grok Build" }));
    const grokBuild = new URL(
      within(await screen.findByRole("dialog", { name: "Add this portal to Grok Build" }))
        .getByRole("link", { name: "Add to Grok Build" })
        .getAttribute("href") ?? "",
    );
    expect(`${grokBuild.protocol}//${grokBuild.host}${grokBuild.pathname}`).toBe("cursor://anysphere.cursor-deeplink/mcp/install");
    expect(JSON.parse(atob(grokBuild.searchParams.get("config") ?? ""))).toEqual({ url: `${window.location.origin}/mcp/proj_checkout` });
    await user.click(screen.getAllByRole("button", { name: "Close" }).at(-1) as HTMLElement);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Add this portal to Grok Build" })).not.toBeInTheDocument());
    expect(screen.getByRole("link", { name: "Create an API key" })).toHaveAttribute("href", expect.stringContaining("/keys?create=true"));
    const clients = screen.getByRole("grid", { name: "Connected clients" });
    expect(within(clients).getByRole("row", { name: /^Claude/ })).toHaveTextContent("receives sign-ins at claude.ai");
    expect(within(clients).getByRole("row", { name: /^Cursor/ })).toHaveTextContent("127.0.0.1:5173");
    await user.click(within(within(clients).getByRole("row", { name: /^Claude/ })).getByRole("button", { name: "Disconnect" }));
    const alert = await screen.findByRole("alertdialog", { name: "Disconnect client?" });
    await user.click(within(alert).getByRole("button", { name: "Disconnect" }));
    expect(await notifications().findByText("Claude disconnected")).toBeInTheDocument();
    expect(requests("DELETE", `${PORTAL_GRANTS}/:grant`)[0]?.params.grant).toBe("pgr_claude");
  });

  it("writes out what a client hides in the name it gave itself, wherever the name stands", async () => {
    signedIn();
    tools({ grants: [portalGrant({ client_name: "Clau\u200bde\u202e" })] });
    on("DELETE", `${PORTAL_GRANTS}/:grant`, noContent);
    const { user } = await renderApp(projectPath("tools?tab=connect"));
    const named = "Clau[U+200B]de[U+202E]";
    await user.click(within(await screen.findByRole("row", { name: (name) => name.startsWith(named) })).getByRole("button", { name: "Disconnect" }));
    const alert = await screen.findByRole("alertdialog", { name: "Disconnect client?" });
    expect(alert).toHaveTextContent(named);
    await user.click(within(alert).getByRole("button", { name: "Disconnect" }));
    expect(await notifications().findByText(`${named} disconnected`)).toBeInTheDocument();
  });

  it("closes the confirmation when disconnecting fails, and names the right it needs", async () => {
    signedIn();
    tools({ grants: [portalGrant()] });
    on("DELETE", `${PORTAL_GRANTS}/:grant`, apiError(404, "not_found", "No such portal client, or you cannot see it."));
    const { user } = await renderApp(projectPath("tools?tab=connect"));
    await user.click(await screen.findByRole("button", { name: "Disconnect" }));
    await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Disconnect" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
  });

  it("offers no disconnecting without the right to manage tools", async () => {
    signedIn({ projectRights: ALL_PROJECT_RIGHTS.filter((r) => r !== "tools.manage") });
    tools({ grants: [portalGrant()] });
    await renderApp(projectPath("tools?tab=connect"));
    await screen.findAllByText(/^Connected /);
    expect(screen.queryByRole("button", { name: "Disconnect" })).not.toBeInTheDocument();
  });

  it("says when the connected clients couldn't load, not that there are none", async () => {
    signedIn();
    tools();
    on("GET", PORTAL_GRANTS, apiError(403, "permission_denied", "You can't see these clients."));
    await renderApp(projectPath("tools?tab=connect"));
    expect(await screen.findByText("The connected clients couldn't load")).toBeInTheDocument();
    expect(screen.queryByText("No clients connected yet")).not.toBeInTheDocument();
  });

  it("explains a portal without clients", async () => {
    signedIn();
    tools();
    await renderApp(projectPath("tools?tab=connect"));
    expect(await screen.findByText("No clients connected yet")).toBeInTheDocument();
  });

  it("switches between the tabs", async () => {
    signedIn();
    tools();
    const { user } = await renderApp(projectPath("tools"));
    await user.click(await screen.findByRole("tab", { name: /^Connect/ }));
    await waitFor(() => expect(window.location.search).toContain("tab=connect"));
    await user.click(screen.getByRole("tab", { name: /^Tools/ }));
    await waitFor(() => expect(window.location.search).toBe(""));
  });

  it("opens the connect tab with the create shortcut", async () => {
    signedIn();
    tools();
    const { user } = await renderApp(projectPath("tools?tab=servers"));
    await screen.findByRole("grid", { name: "Servers" });
    await user.keyboard("c");
    await waitFor(() => expect(window.location.search).toContain("tab=connect"));
  });
});
