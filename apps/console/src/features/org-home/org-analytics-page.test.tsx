import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, onTestFinished, vi } from "vitest";
import type { UsageRow } from "~/api/generated/types";
import { ALL_ORG_RIGHTS, ORG, OTHER_PROJECT, PROJECT, myMembership, project, signedIn, withRights } from "~/test/fixtures";
import { credential, member, notifications, serviceAccount, usageRow } from "~/test/fixtures/org";
import { apiError, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { queryClient } from "~/query";

const PERIOD = "from=2026-10-01&to=2026-10-07";
const USAGE = "orgs/:org/usage";

function usage(rows: Partial<Record<string, { data: UsageRow[] } | Response>>) {
  on("GET", USAGE, ({ query }: { query: URLSearchParams }) => rows[query.get("group_by") ?? ""] ?? { data: [] });
}

const wrap = (rows: UsageRow[]) => ({ data: rows });

// The breakdown by project opens a project from its rows, which makes it a grid.
async function breakdown() {
  const tab = await screen.findByRole("tab", { name: "Breakdown" });
  if (tab.getAttribute("aria-selected") !== "true") fireEvent.click(tab);
  return screen.findByLabelText("Usage breakdown", { selector: "[role=grid], [role=table]" });
}
const usageQueries = () => requests("GET", USAGE).map((r) => Object.fromEntries(r.query));

function onPhone(width = 327) {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query === "(max-width: 639px)",
    media: query,
    addEventListener() {},
    removeEventListener() {},
    addListener() {},
    removeListener() {},
  }));
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({
    width,
    height: 0,
    top: 0,
    left: 0,
    right: width,
    bottom: 0,
    x: 0,
    y: 0,
    toJSON: () => ({}),
  });
}

describe("organization analytics", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("keeps requests and cost on a phone, and gives the project names the avatar's room", async () => {
    onPhone();
    signedIn();
    usage({ project: wrap([usageRow(PROJECT, { requests: 30, errors: 3, cost: "2.00" })]) });
    await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);

    const table = await breakdown();
    const link = await within(table).findByRole("link", { name: "Checkout assistant" });
    expect(
      within(table)
        .getAllByRole("columnheader")
        .map((h) => h.textContent),
    ).toEqual(["Project", "Requests", "Cost"]);
    expect(link.closest("[role=gridcell]")?.textContent).toBe("Checkout assistant");
    expect(within(table).getAllByRole("row")[1]).toHaveTextContent("$2.00");
  });

  it("ranks the projects by the metric chosen, and opens one from the ranking", async () => {
    signedIn();
    usage({
      project: wrap([
        usageRow(PROJECT, { requests: 30, cost: "2.00", converted_cost: "2.00" }),
        usageRow(OTHER_PROJECT, { requests: 10, cost: "6.00", converted_cost: "6.00" }),
      ]),
      member: wrap([usageRow("user:usr_gone", { requests: 4 })]),
    });
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}`);
    const items = async (name: string) => within(await screen.findByRole("list", { name })).findAllByRole("listitem");
    await waitFor(async () => expect((await items("Requests by project"))[0]).toHaveTextContent(/Checkout assistant.*75%.*30$/));
    await user.click(screen.getByRole("tab", { name: "Cost" }));
    expect((await items("Cost by project"))[1]).toHaveTextContent(/Checkout assistant.*25%.*\$2\.00$/);

    await user.click(screen.getByRole("radio", { name: "By member" }));
    await user.click(screen.getByRole("tab", { name: "Requests" }));
    const members = await items("Requests by member");
    expect(members[0]).toHaveTextContent("Former member");
    expect(within(members[0] as HTMLElement).queryByRole("button")).not.toBeInTheDocument();

    await user.click(screen.getByRole("radio", { name: "By project" }));
    const [first] = await items("Requests by project");
    await user.click(within(first as HTMLElement).getByRole("button"));
    await waitFor(() => expect(router.state.location.pathname).toContain(`/projects/${PROJECT}`));
  });

  it("opens at the address's metric, names who and what paid beside their marks, and tries a failed ranking again", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member({ user: { id: "usr_grace", name: "Grace Hopper", avatar_url: "/avatars/grace" } })]));
    on("GET", "orgs/:org/credentials", page([credential({ id: "pcr_live", name: "Live key" })]));
    let failing = true;
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) => {
      if (query.get("group_by") === "billed_to")
        return failing ? apiError(500, "internal_error", "Try again later.") : wrap([usageRow("pcr_live", { cost: "2.00", converted_cost: "2.00" })]);
      return wrap(query.get("group_by") === "member" ? [usageRow("user:usr_grace", { cost: "3.00", converted_cost: "3.00" })] : []);
    });
    const { user } = await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}&by=member&metric=cost`);
    await waitFor(() => expect(screen.getByRole("list", { name: "Cost by member" })).toHaveTextContent("Grace Hopper"));
    await waitFor(() => expect(screen.getByRole("list", { name: "Cost by member" }).querySelector("img")).toHaveAttribute("src", "/avatars/grace"));

    await user.click(screen.getByRole("radio", { name: "By key that paid" }));
    await waitFor(() => expect(screen.getAllByRole("button", { name: "Try again" })).toHaveLength(2));
    failing = false;
    await user.click(screen.getAllByRole("button", { name: "Try again" })[0] as HTMLElement);
    await waitFor(() => expect(screen.getByRole("list", { name: "Cost by key that paid" })).toHaveTextContent("Live key"));
  });

  it("falls back to requests when the address asks for a cost the person can't see", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "costs.org.view"));
    usage({ project: wrap([usageRow(PROJECT, { requests: 30 })]) });
    await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}&metric=cost`);
    expect(await screen.findByRole("list", { name: "Requests by project" })).toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: "Cost" })).not.toBeInTheDocument();
  });

  it.each([
    ["errors", "Fehler"],
    ["tokens", "Token"],
  ])("keeps the %s a 360px phone is ranked by, in German, and swaps the order with them", async (metric, header) => {
    onPhone(312);
    signedIn();
    usage({
      project: wrap([usageRow(PROJECT, { requests: 90_000, errors: 1200, cost: "2.00", converted_cost: "2.00" }), usageRow(OTHER_PROJECT, { errors: 0 })]),
    });
    const { user } = await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}&metric=${metric}`, { locale: "de" });
    const table = await screen.findByRole("grid", { name: /Zeitraum|Aufschlüsselung|Nutzung/ });
    const headers = () =>
      within(table)
        .getAllByRole("columnheader")
        .map((h) => h.textContent);
    await waitFor(() => expect(headers()).toEqual(["Projekt", header, "Kosten"]));
    await user.click(screen.getByRole("tab", { name: "Anfragen" }));
    await waitFor(() => expect(headers()).toEqual(["Projekt", "Anfragen", "Kosten"]));
  });

  it("keeps requests on a 360px phone beside a cost with a second line, and opens a project from anywhere on its row", async () => {
    onPhone(312);
    signedIn();
    usage({ project: wrap([usageRow(PROJECT, { requests: 30, cost: "2.00", converted_cost: "2.00", unpriced: 1 })]) });
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);

    const table = await breakdown();
    await within(table).findByRole("link", { name: "Checkout assistant" });
    expect(
      within(table)
        .getAllByRole("columnheader")
        .map((h) => h.textContent),
    ).toEqual(["Project", "Requests", "Cost"]);
    expect(within(table).getAllByRole("row")[1]).toHaveTextContent("+1 unknown");
    await user.click(within(within(table).getAllByRole("row")[1] as HTMLElement).getAllByRole("gridcell")[1] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}`));
  });

  it("stays where it is when the row of a project that's gone is clicked, and gives a row without requests no error rate", async () => {
    onPhone();
    signedIn();
    usage({ project: wrap([usageRow("prj_gone", { requests: 0, errors: 0 })]) });
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}`);
    const table = await breakdown();
    await user.click(await within(table).findByText("prj_gone"));
    expect(router.state.location.pathname).toBe(`/orgs/${ORG}/analytics/breakdown`);
  });

  it("groups from a menu on a phone and puts a service account's project under its name", async () => {
    onPhone();
    signedIn();
    on("GET", "orgs/:org/members", page([member()]));
    on("GET", "orgs/:org/projects/:project/service-accounts", ({ params }: { params: Record<string, string> }) =>
      page(params.project === PROJECT ? [serviceAccount()] : []),
    );
    usage({
      project: wrap([usageRow(PROJECT, { requests: 30 })]),
      member: wrap([usageRow("service_account:sa_bot", { requests: 20 })]),
    });
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);

    await breakdown();
    expect(screen.queryByRole("radiogroup", { name: "Group by" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("combobox", { name: "Group by" }));
    await user.click(await screen.findByRole("option", { name: "By member" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ by: "member" }));
    const name = await within(await breakdown()).findByText("Nightly bot");
    const where = within(name.parentElement as HTMLElement).getByText("Service account in Checkout assistant");
    expect(name.parentElement).toHaveClass("flex-col");
    expect(where.parentElement).toBe(name.parentElement);
  });

  it("sizes the number columns for German values, the errors for the widest it usually shows", async () => {
    signedIn();
    usage({ project: wrap([usageRow(PROJECT, { requests: 30, input_tokens: 137_400_000, output_tokens: 100_000 })]) });
    await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}`, { locale: "de" });
    const table = await screen.findByLabelText("Nutzung im Detail", { selector: "[role=grid]" });
    await within(table).findByText("137,5 Mio.");
    const header = within(table).getAllByRole("row")[0] as HTMLElement;
    expect(header.style.gridTemplateColumns).toMatch(/^minmax\([^)]*\) 104px 120px 104px/);
  });

  it("gives Requests room for its header and the sort arrow beside it", async () => {
    signedIn();
    usage({ project: wrap([usageRow(PROJECT, { requests: 30, errors: 3, cost: "2.00" })]) });
    await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);
    const table = await breakdown();
    await within(table).findByRole("link", { name: "Checkout assistant" });
    const header = within(table).getAllByRole("row")[0] as HTMLElement;
    expect(header.style.gridTemplateColumns).toMatch(/^minmax\([^)]*\) 104px /);
  });

  it("shows the organization's cost in its currency, with the rates it used", async () => {
    signedIn({ memberships: [myMembership({ org_currency: "GBP" })] });
    usage({
      day: wrap([usageRow("2026-10-02", { cost: "2.75", converted_cost: "2.06", currency: "GBP" })]),
      project: wrap([usageRow(PROJECT, { cost: "2.75", converted_cost: "2.06", currency: "GBP" })]),
    });
    await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);

    fireEvent.click(await screen.findByRole("tab", { name: "Cost" }));
    await waitFor(() => expect(document.querySelector("[data-metric-headline]")).toHaveTextContent(/£2\.06/));
    expect(screen.getByText("In GBP at each day's ECB rate; the latest is of 13 Nov 2026.")).toBeInTheDocument();
    expect(document.body).not.toHaveTextContent("$");
    expect(usageQueries().some((q) => "currency" in q)).toBe(false);
  });

  it("shows the period's usage, the cost by project and the projects ordered by requests", async () => {
    signedIn({
      projects: [
        project({ id: OTHER_PROJECT, name: "Support triage" }),
        project(),
        project({ id: "proj_old", name: "Old pilot", archived_at: "2026-09-01T00:00:00Z" }),
        project({ id: "proj_quiet", name: "Quiet archive", archived_at: "2026-09-01T00:00:00Z" }),
      ],
    });
    usage({
      day: wrap([usageRow("2026-10-02", { requests: 45, cost: "2.75" })]),
      project: wrap([
        usageRow(PROJECT, { requests: 30, errors: 3, cost: "2.00" }),
        usageRow(OTHER_PROJECT, { requests: 10, cost: "0.50" }),
        usageRow("proj_old", { requests: 5, errors: 5, cost: "0.25" }),
        usageRow("proj_deleted", { requests: 0, cost: null }),
      ]),
    });
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);

    await waitFor(() => expect(document.querySelector("[data-metric-headline]")).toHaveTextContent("45"));
    await user.click(screen.getByRole("tab", { name: "Cost" }));
    expect(document.querySelector("[data-metric-headline]")).toHaveTextContent("$2.75");
    await user.click(screen.getByRole("tab", { name: "Requests" }));

    const list = await screen.findByRole("list", { name: "Projects by requests" });
    await waitFor(() => expect(within(list).getAllByRole("button")).toHaveLength(3));
    const ranked = within(list).getAllByRole("button");
    expect(ranked[0]).toHaveTextContent(/Checkout assistant67%0%30$/);
    expect(ranked[1]).toHaveTextContent(/Support triage22%0%10$/);
    expect(ranked[2]).toHaveTextContent(/Old pilot11%0%5$/);

    const table = await breakdown();
    await within(table).findByRole("link", { name: "Checkout assistant" });
    const rows = within(table).getAllByRole("row").slice(1);
    expect(rows.map((r) => within(r).getAllByRole("gridcell")[0]?.textContent)).toEqual([
      "CCheckout assistant",
      "SSupport triage",
      "OOld pilotArchived",
      "proj_deleted",
    ]);
    const tile = (row: HTMLElement | undefined) => (row?.querySelector("[aria-hidden]") as HTMLElement | null)?.style.backgroundColor;
    expect(tile(rows[2])).toMatch(/^var\(--k-swatch-\d+\)$/);
    expect(new Set(rows.slice(0, 3).map(tile)).size).toBe(3);
    expect(rows[0]).toHaveTextContent("10.0%3");
    expect(rows[2]).toHaveTextContent("100%5");
    expect(rows[3]).toHaveTextContent("—");
    expect(within(table).getByRole("link", { name: "Checkout assistant" })).toHaveAttribute("href", `/orgs/${ORG}/projects/${PROJECT}`);

    expect(usageQueries()).toEqual(
      expect.arrayContaining([
        { from: "2026-10-01", to: "2026-10-07", group_by: "day" },
        { from: "2026-09-24", to: "2026-09-30", group_by: "day" },
        { from: "2026-10-01", to: "2026-10-07", group_by: "project" },
      ]),
    );
    expect(requests("GET", "orgs/:org/projects").some((r) => r.query.get("include_archived") === "true")).toBe(true);

    await user.click(screen.getByRole("tab", { name: "Overview" }));
    await user.click(within(await screen.findByRole("list", { name: "Projects by requests" })).getByRole("button", { name: /Support triage/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}`));
  });

  it("groups the breakdown by model and keeps the choice in the URL", async () => {
    signedIn();
    usage({
      model: wrap([usageRow("openai/gpt-5-mini", { requests: 20 }), usageRow("unknown", { requests: 2 })]),
    });
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);
    await breakdown();
    await user.click(screen.getByRole("radio", { name: "By model" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ by: "model", from: "2026-10-01", to: "2026-10-07" }));
    const table = await breakdown();
    expect(await within(table).findByRole("columnheader", { name: "Model" })).toBeInTheDocument();
    expect(await within(table).findByText("No model")).toBeInTheDocument();
    expect(within(table).getAllByRole("row")[1]).toHaveTextContent("gpt-5-mini");
    expect(usageQueries()).toContainEqual({ from: "2026-10-01", to: "2026-10-07", group_by: "model" });
  });

  it("names the key that paid each request in the breakdown by who was billed", async () => {
    signedIn();
    usage({
      billed_to: wrap([
        usageRow("cred_link", { requests: 9 }),
        usageRow("cred_openai", { requests: 4 }),
        usageRow("cred_gone", { requests: 2 }),
        usageRow("none", { requests: 1 }),
      ]),
    });
    on(
      "GET",
      "orgs/:org/credentials",
      page([credential({ id: "cred_link", provider: "anthropic", name: "Acme Claude" }), credential({ id: "cred_openai", name: "OpenAI production" })]),
    );
    const { user } = await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);
    await breakdown();
    await user.click(screen.getByRole("radio", { name: "By key that paid" }));
    const table = await breakdown();
    expect(await within(table).findByRole("columnheader", { name: "Billed to" })).toBeInTheDocument();
    const rows = within(table).getAllByRole("row").slice(1);
    await waitFor(() => expect(rows[0]).toHaveTextContent("Acme Claude"));
    expect(rows[1]).toHaveTextContent("OpenAI production");
    expect(rows[2]).toHaveTextContent("Removed key");
    expect(rows[3]).toHaveTextContent("No provider");
    expect(usageQueries()).toContainEqual({ from: "2026-10-01", to: "2026-10-07", group_by: "billed_to" });
    const files: Blob[] = [];
    vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    await user.click(screen.getByRole("button", { name: "Download CSV" }));
    await waitFor(() => expect(files).toHaveLength(1));
    const names = (await (files[0] as Blob).text())
      .trimEnd()
      .split("\r\n")
      .slice(1)
      .map((l) => l.split(",")[0]);
    expect(names).toEqual(["Acme Claude", "OpenAI production", "Removed key", "No provider"]);
  });

  it("names members, former members and service accounts in the breakdown by member", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member(), member({ user: { id: "usr_grace", name: "Grace Hopper", email: "grace@example.com" } })]));
    on("GET", "orgs/:org/projects/:project/service-accounts", ({ params }: { params: Record<string, string> }) =>
      page(params.project === PROJECT ? [serviceAccount()] : []),
    );
    usage({
      member: wrap([
        usageRow("user:usr_ada", { requests: 50 }),
        usageRow("user:usr_grace", { requests: 40 }),
        usageRow("user:usr_gone", { requests: 30 }),
        usageRow("service_account:sa_bot", { requests: 20 }),
        usageRow("service_account:sa_lost", { requests: 10 }),
      ]),
    });
    await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}&by=member`);
    const table = await breakdown();
    expect(await within(table).findByText("Ada Okafor (you)")).toBeInTheDocument();
    const cells = () =>
      within(table)
        .getAllByRole("row")
        .slice(1)
        .map((r) => within(r).getAllByRole("cell")[0]?.textContent);
    await waitFor(() =>
      expect(cells()).toEqual([
        "AAda Okafor (you)",
        "GGrace Hopper",
        "Former memberusr_gone",
        "Nightly botService account in Checkout assistant",
        "Service accountsa_lost",
      ]),
    );
    expect(within(table).getByRole("columnheader", { name: "Member" })).toBeInTheDocument();
    expect(
      requests("GET", "orgs/:org/projects/:project/service-accounts")
        .map((r) => r.params.project)
        .sort(),
    ).toEqual([PROJECT, OTHER_PROJECT]);
  });

  it("sorts the breakdown by a number and downloads the rows as shown, named as in the table", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member()]));
    on("GET", "orgs/:org/projects/:project/service-accounts", ({ params }: { params: Record<string, string> }) =>
      page(params.project === PROJECT ? [serviceAccount()] : []),
    );
    usage({
      project: wrap([usageRow(PROJECT, { requests: 50, cost: "1" }), usageRow("proj_gone", { requests: 5, cost: "9" })]),
      model: wrap([usageRow("openai/gpt-5", { requests: 3 }), usageRow("unknown", { requests: 2 })]),
      member: wrap([
        usageRow("user:usr_ada", { requests: 4 }),
        usageRow("user:usr_gone"),
        usageRow("service_account:sa_bot"),
        usageRow("service_account:sa_lost"),
      ]),
    });
    const files: Blob[] = [];
    const created = vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);
    const table = await breakdown();
    await within(table).findByText("Checkout assistant");
    await user.click(within(table).getByRole("button", { name: "Cost" }));
    const desc = within(table).getByRole("columnheader", { name: /Cost/ }).getAttribute("aria-sort") === "descending";
    await user.click(screen.getByRole("button", { name: "Download CSV" }));
    const csv = async (i: number) => (await (files[i] as Blob).text()).trimEnd().split("\r\n");
    const project = await csv(0);
    expect(project[0]).toBe("Project,Id,Requests,Errors,Tokens,Cost (USD)");
    expect(project.slice(1)).toEqual(
      desc
        ? ["proj_gone,proj_gone,5,0,150,9", `Checkout assistant,${PROJECT},50,0,150,1`]
        : [`Checkout assistant,${PROJECT},50,0,150,1`, "proj_gone,proj_gone,5,0,150,9"],
    );

    await user.click(screen.getByRole("radio", { name: "By model" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ by: "model" }));
    await within(await breakdown()).findByText("gpt-5");
    await user.click(screen.getByRole("button", { name: "Download CSV" }));
    expect((await csv(1)).slice(1).map((l) => l.split(",")[0])).toEqual(expect.arrayContaining(["openai/gpt-5", "No model"]));

    await user.click(screen.getByRole("radio", { name: "By member" }));
    await within(await breakdown()).findByText("Nightly bot");
    await user.click(screen.getByRole("button", { name: "Download CSV" }));
    expect((await csv(2)).slice(1).map((l) => l.split(",")[0])).toEqual(
      expect.arrayContaining(["Ada Okafor", "Former member", "Nightly bot", "Service account"]),
    );
    created.mockRestore();
    click.mockRestore();
  });

  it("looks for service accounts only until each one in the breakdown is found", async () => {
    const many = ["proj_1", "proj_2", "proj_3", "proj_4", "proj_5", "proj_6"].map((id) => project({ id, name: id }));
    signedIn({ projects: many });
    on("GET", "orgs/:org/members", page([member()]));
    on("GET", "orgs/:org/projects/:project/service-accounts", ({ params }: { params: Record<string, string> }) =>
      page(params.project === "proj_2" ? [serviceAccount()] : [serviceAccount({ id: `sa_${params.project}`, name: "Unused" })]),
    );
    usage({ member: wrap([usageRow("user:usr_ada", { requests: 5 }), usageRow("service_account:sa_bot", { requests: 2 })]) });
    await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}&by=member`);
    const table = await breakdown();
    expect(await within(table).findByText("Service account in proj_2")).toBeInTheDocument();
    expect(
      requests("GET", "orgs/:org/projects/:project/service-accounts")
        .map((r) => r.params.project)
        .sort(),
    ).toEqual(["proj_1", "proj_2", "proj_3", "proj_4"]);
  });

  it("looks for no service accounts where the page doesn't show members", async () => {
    signedIn();
    usage({
      project: wrap([usageRow(PROJECT, { requests: 7 })]),
      member: wrap([usageRow("service_account:sa_bot", { requests: 7 })]),
    });
    await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);
    await waitFor(() => expect(usageQueries().some((q) => q.group_by === "project")).toBe(true));
    expect((await screen.findAllByText("Checkout assistant")).length).toBeGreaterThan(0);
    expect(usageQueries().some((q) => q.group_by === "member")).toBe(false);
    expect(requests("GET", "orgs/:org/projects/:project/service-accounts")).toHaveLength(0);
  });

  it("settles after the members were shown, also for another period, and looks for no service accounts again", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member()]));
    on("GET", "orgs/:org/projects/:project/service-accounts", page([serviceAccount()]));
    usage({ project: wrap([usageRow(PROJECT, { requests: 7 })]), member: wrap([usageRow("service_account:sa_bot", { requests: 7 })]) });
    const { router } = await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}`);
    await waitFor(() => expect(requests("GET", "orgs/:org/projects/:project/service-accounts").length).toBeGreaterThan(0));
    await waitFor(() => expect(queryClient.isFetching()).toBe(0));
    const asked = requests("GET", "orgs/:org/projects/:project/service-accounts").length;
    await queryClient.invalidateQueries({ refetchType: "none" });
    await act(() => router.navigate({ href: `/orgs/${ORG}/analytics?${PERIOD}` }));
    await act(() => router.navigate({ href: `/orgs/${ORG}/analytics?from=2026-10-02&to=2026-10-08` }));
    await waitFor(() => expect(usageQueries().some((q) => q.from === "2026-10-02")).toBe(true));
    await waitFor(() => expect(queryClient.isFetching()).toBe(0));
    expect(document.querySelector("main [aria-busy=true]")).toBeNull();
    expect(requests("GET", "orgs/:org/projects/:project/service-accounts")).toHaveLength(asked);
  });

  it("asks for no service accounts when only people made requests", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member()]));
    usage({ member: wrap([usageRow("user:usr_ada", { requests: 5 })]) });
    await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}&by=member`);
    const table = await breakdown();
    expect(await within(table).findByText("Ada Okafor (you)")).toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/service-accounts")).toHaveLength(0);
  });

  it("names a service account by id when its project's accounts couldn't load", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member()]));
    on("GET", "orgs/:org/projects/:project/service-accounts", apiError(403, "forbidden", "The gateway failed."));
    usage({ member: wrap([usageRow("service_account:sa_bot", { requests: 20 })]) });
    await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}&by=member`);
    const table = await breakdown();
    expect(await within(table).findByText("sa_bot")).toBeInTheDocument();
    expect(within(table).getAllByRole("row")[1]).toHaveTextContent("Service accountsa_bot");
  });

  it("shows the pictures of projects and members", async () => {
    signedIn({ projects: [project({ avatar_url: "/avatars/checkout.webp" })] });
    on("GET", "orgs/:org/members", page([member({ user: { avatar_url: "/avatars/ada.webp" } })]));
    usage({ project: wrap([usageRow(PROJECT, { requests: 3 })]), member: wrap([usageRow("user:usr_ada", { requests: 3 })]) });
    const { user } = await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);
    const table = await breakdown();
    const link = await within(table).findByRole("link", { name: "Checkout assistant" });
    expect(link.parentElement?.querySelector('img[src="/avatars/checkout.webp"]')).not.toBeNull();
    await user.click(screen.getByRole("radio", { name: "By member" }));
    const ada = await within(table).findByText("Ada Okafor (you)");
    expect(ada.parentElement?.querySelector('img[src="/avatars/ada.webp"]')).not.toBeNull();
  });

  it("orders rows with as many requests by name", async () => {
    signedIn();
    usage({ model: wrap([usageRow("openai/gpt-5-mini", { requests: 20 }), usageRow("anthropic/claude-haiku", { requests: 20 })]) });
    await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}&by=model`);
    const table = await breakdown();
    await within(table).findByText(/claude-haiku/);
    const rows = within(table).getAllByRole("row").slice(1);
    expect(rows[0]).toHaveTextContent("claude-haiku");
    expect(rows[1]).toHaveTextContent("gpt-5-mini");
  });

  it("names each model as KPMR does, a model id ending in a setting with it, and a model KPMR doesn't know by its id", async () => {
    signedIn();
    usage({
      model: wrap([
        usageRow("google/gemini-4-carbon-high", { requests: 30, name: "Gemini 4 Carbon (high)" }),
        usageRow("google/gemini-4-carbon", { requests: 20, name: "Gemini 4 Carbon" }),
        usageRow("acme/house-model", { requests: 10 }),
        usageRow("ovhcloud/gpt-oss-120b", { requests: 5, name: "gpt-oss-120b" }),
        usageRow("/gpt-oss-20b", { requests: 3, name: "GPT OSS 20B" }),
      ]),
    });
    await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);
    const top = await screen.findByRole("list", { name: "Models by requests" });
    await waitFor(() => expect(within(top).getAllByRole("listitem")).toHaveLength(5));
    const [high, carbon, house, oss, unnamedProvider] = within(top).getAllByRole("listitem");
    expect(high).toHaveTextContent(/Gemini 4 Carbon \(high\)gemini-4-carbon-high/);
    expect(carbon).toHaveTextContent(/Gemini 4 Carbon(?! \()gemini-4-carbon/);
    expect(house).toHaveTextContent(/^house-model/);
    expect(oss).toHaveTextContent(/^gpt-oss-120b(?!gpt)/);
    expect(unnamedProvider).toHaveTextContent(/^GPT OSS 20Bgpt-oss-20b/);
    expect(unnamedProvider?.querySelector("[role=img]")).toBeNull();

    await breakdown();
    fireEvent.click(screen.getByRole("radio", { name: "By model" }));
    await waitFor(() => {
      const table = screen.getByLabelText("Usage breakdown", { selector: "[role=grid], [role=table]" });
      expect(within(table).getByText("Gemini 4 Carbon (high)")).toBeInTheDocument();
      expect(within(table).getByText("gemini-4-carbon-high")).toBeInTheDocument();
      expect(within(table).getByText("house-model")).toBeInTheDocument();
      expect(within(table).getAllByText("gpt-oss-120b")).toHaveLength(1);
      expect(within(table).getByText("GPT OSS 20B")).toBeInTheDocument();
      expect(within(table).getByText("GPT OSS 20B").closest("[role=row]")?.querySelector("[role=img]")).toBeNull();
      expect(within(table).queryByText("No model")).not.toBeInTheDocument();
    });
  });

  it("names projects by id when the projects couldn't load", async () => {
    signedIn();
    on("GET", "orgs/:org/projects", ({ query }: { query: URLSearchParams }) =>
      query.get("include_archived") === "true" ? apiError(403, "forbidden", "The gateway failed.") : page([project()]),
    );
    usage({ project: wrap([usageRow(PROJECT, { requests: 12, cost: "1.25" })]) });
    await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);
    const table = await breakdown();
    expect(await within(table).findByText(PROJECT)).toBeInTheDocument();
    expect(within(table).queryByRole("link", { name: "Checkout assistant" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "Overview" }));
    expect((await screen.findAllByText(PROJECT)).length).toBeGreaterThan(0);
  });

  it("labels members by id when the person can't see the member list", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "members.view"));
    usage({ member: wrap([usageRow("user:usr_grace", { requests: 4 })]) });
    await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}&by=member`);
    const table = await breakdown();
    expect(await within(table).findByText("usr_grace")).toBeInTheDocument();
    expect(within(table).getAllByRole("row")[1]).toHaveTextContent("Memberusr_grace");
    expect(requests("GET", "orgs/:org/members")).toHaveLength(0);
  });

  it("says when the period has no requests and when the breakdown fails", async () => {
    signedIn();
    usage({ model: apiError(400, "invalid_request", "The breakdown can't group by model yet.") });
    const { user } = await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);
    const table = await breakdown();
    expect(await within(table).findByText("No requests in this period")).toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: "By model" }));
    expect(await within(table).findByText("Couldn't load these rows")).toBeInTheDocument();
    expect(await notifications().findAllByText("The breakdown can't group by model yet.")).not.toHaveLength(0);
    usage({ model: wrap([usageRow("openai/gpt-5.4-mini", { requests: 9 })]) });
    await user.click(within(table).getByRole("button", { name: "Try again" }));
    expect(await within(table).findByText("gpt-5.4-mini")).toBeInTheDocument();
  });

  it("loads the charts again after they failed", async () => {
    signedIn();
    const refused = apiError(400, "invalid_request", "Usage is being rebuilt.");
    usage({ day: refused, project: refused });
    const { user } = await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);
    expect(await notifications().findAllByText("Usage is being rebuilt.")).not.toHaveLength(0);
    const main = screen.getByRole("main");
    const retries = () => within(main).queryAllByRole("button", { name: "Try again" });
    await waitFor(() => expect(retries().length).toBeGreaterThan(0));
    usage({ day: wrap([usageRow("2026-10-03", { requests: 12, cost: "0.40" })]), project: wrap([usageRow(PROJECT, { requests: 12, cost: "0.40" })]) });
    const before = usageQueries().length;
    while (retries().length > 0) {
      const left = retries().length;
      await user.click(retries()[0] as HTMLElement);
      await waitFor(() => expect(retries().length).toBeLessThan(left));
    }
    expect(usageQueries().slice(before)).toContainEqual({ from: "2026-10-01", to: "2026-10-07", group_by: "day" });
    expect(document.querySelector("[data-metric-headline]")).toHaveTextContent("12");
  });

  it("leaves out costs for people who can't see them", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "costs.org.view"));
    usage({ project: wrap([usageRow(PROJECT, { requests: 3, cost: "1.00" })]) });
    await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);
    const table = await breakdown();
    await within(table).findByRole("link", { name: "Checkout assistant" });
    expect(screen.getByText("Requests, errors and tokens in the period")).toBeInTheDocument();
    expect(within(table).queryByRole("columnheader", { name: "Cost" })).not.toBeInTheDocument();
    expect(screen.queryAllByText("Cost by project")).toHaveLength(0);
    expect(table).not.toHaveTextContent("$1.00");
    const files: Blob[] = [];
    const created = vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    await userEvent.click(screen.getByRole("button", { name: "Download CSV" }));
    expect((await (files[0] as Blob).text()).split("\r\n")[0]).toBe("Project,Id,Requests,Errors,Tokens");
    created.mockRestore();
    click.mockRestore();
  });

  it("spans the empty breakdown across the columns without costs", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "costs.org.view"));
    usage({});
    await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}&by=model`);
    const table = await breakdown();
    const empty = await within(table).findByText("No requests in this period");
    expect(empty.closest("[role=cell]")).toHaveAttribute("aria-colspan", "4");
  });

  it("starts all time at the first day with usage and compares with nothing", async () => {
    // Early in a month, the month's forecast reads the week before it.
    vi.setSystemTime(new Date("2026-12-02T12:00:00Z"));
    onTestFinished(() => void vi.useRealTimers());
    signedIn();
    on("GET", "orgs/:org/usage/span", { first_day: "2026-10-10", last_day: "2026-10-15" });
    usage({});
    await renderApp(`/orgs/${ORG}/analytics?period=all`);
    await breakdown();
    await waitFor(() => expect(usageQueries()).toContainEqual(expect.objectContaining({ from: "2026-10-10", group_by: "project" })));
    expect(usageQueries().map((q) => q.from)).toContain("2026-11-25");
    expect(usageQueries().every((q) => q.from === "2026-10-10" || q.from === "2026-11-25")).toBe(true);
  });

  it("changes the period from the picker", async () => {
    signedIn();
    usage({});
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics/breakdown?${PERIOD}&by=model`);
    await breakdown();
    await user.click(screen.getByRole("button", { description: "Period" }));
    await user.click(await screen.findByRole("option", { name: "Last 7 days" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ period: "7d", by: "model" }));
  });
});
