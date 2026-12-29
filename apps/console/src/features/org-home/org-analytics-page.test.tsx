import { act, fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, onTestFinished, vi } from "vitest";
import type { UsageRow } from "~/api/generated/types";
import { ALL_ORG_RIGHTS, ORG, OTHER_PROJECT, PROJECT, myMembership, project, signedIn, withRights } from "~/test/fixtures";
import { credential, member, notifications, serviceAccount, usageRow } from "~/test/fixtures/org";
import { apiError, on, page, requests } from "~/test/network";
import { chosenFigure } from "~/test/charted";
import { renderApp } from "~/test/render";
import { queryClient } from "~/query";

const PERIOD = "from=2026-10-01&to=2026-10-07";
const USAGE = "orgs/:org/usage";
const ACCOUNTS = "orgs/:org/service-accounts";

function usage(rows: Partial<Record<string, { data: UsageRow[] } | Response>>) {
  on("GET", USAGE, ({ query }: { query: URLSearchParams }) => rows[query.get("group_by") ?? ""] ?? { data: [] });
}

const wrap = (rows: UsageRow[]) => ({ data: rows });

async function breakdown(name = "Projects") {
  const tab = await screen.findByRole("tab", { name });
  if (tab.getAttribute("aria-selected") !== "true") fireEvent.click(tab);
  return screen.findByLabelText(`${name} in the period`, { selector: "[role=grid], [role=table]" });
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

  it("keeps requests and cost on a phone, and a project's name whole", async () => {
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
    ).toEqual(["Projects", "Requests", "Cost"]);
    expect(link.firstElementChild).toHaveClass("line-clamp-2");
    expect(within(table).getAllByRole("row")[1]).toHaveTextContent("$2.00");
  });

  it("ranks the keys that paid by the figure chosen, without a link for any", async () => {
    signedIn();
    on("GET", "orgs/:org/credentials", page([credential({ id: "pcr_live", name: "Live key" })]));
    usage({
      billed_to: wrap([
        usageRow("pcr_live", { requests: 30, cost: "2.00", converted_cost: "2.00" }),
        usageRow("none", { requests: 10, cost: "6.00", converted_cost: "6.00" }),
      ]),
    });
    const { user } = await renderApp(`/orgs/${ORG}/analytics/provider-keys?${PERIOD}`);
    const items = async (name: string) => within(await screen.findByRole("list", { name })).findAllByRole("listitem");
    await waitFor(async () => expect((await items("Requests by key that paid"))[0]).toHaveTextContent(/Live key.*75%.*30$/));
    await user.click(screen.getByRole("tab", { name: /^Cost(?! and)/ }));
    const ranked = await items("Cost by key that paid");
    expect(ranked[1]).toHaveTextContent(/Live key.*25%.*\$2\.00$/);
    expect(within(ranked[1] as HTMLElement).queryByRole("link")).not.toBeInTheDocument();
    expect(within(await breakdown("Provider keys")).getAllByRole("row")[1]).toHaveTextContent("No provider");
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
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}&metric=cost`);
    await waitFor(() => expect(screen.getByRole("list", { name: "Share of cost" })).toHaveTextContent("Grace Hopper"));
    await waitFor(() => expect(screen.getByRole("list", { name: "Share of cost" }).querySelector("img")).toHaveAttribute("src", "/avatars/grace"));

    await router.navigate({ href: `/orgs/${ORG}/analytics/provider-keys?${PERIOD}&metric=cost` });
    await waitFor(() => expect(screen.getAllByRole("button", { name: "Try again" })).toHaveLength(2));
    failing = false;
    await user.click(screen.getAllByRole("button", { name: "Try again" })[0] as HTMLElement);
    await waitFor(() => expect(screen.getByRole("list", { name: "Cost by key that paid" })).toHaveTextContent("Live key"));
  });

  it("falls back to requests when the address asks for a cost the person can't see", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "costs.org.view"));
    usage({ billed_to: wrap([usageRow("none", { requests: 30 })]) });
    await renderApp(`/orgs/${ORG}/analytics/provider-keys?${PERIOD}&metric=cost`);
    expect(await screen.findByRole("list", { name: "Requests by key that paid" })).toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: /^Cost(?! and)/ })).not.toBeInTheDocument();
  });

  it.each([
    ["errors", "Fehler"],
    ["tokens", "Token"],
  ])("keeps the %s a 360px phone is ranked by, in German", async (metric, header) => {
    onPhone(312);
    signedIn();
    usage({
      project: wrap([usageRow(PROJECT, { requests: 90_000, errors: 1200, cost: "2.00", converted_cost: "2.00" }), usageRow(OTHER_PROJECT, { errors: 0 })]),
    });
    await renderApp(`/orgs/${ORG}/analytics/projects?${PERIOD}&metric=${metric}`, { locale: "de" });
    const table = await screen.findByRole("grid", { name: /Zeitraum|Aufschlüsselung|Nutzung/ });
    const headers = () =>
      within(table)
        .getAllByRole("columnheader")
        .map((h) => h.textContent);
    await waitFor(() => expect(headers()).toEqual(["Projekte", header, "Kosten"]));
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
    ).toEqual(["Projects", "Requests", "Cost"]);
    expect(within(table).getAllByRole("row")[1]).toHaveTextContent("+1 unknown");
    await user.click(within(within(table).getAllByRole("row")[1] as HTMLElement).getAllByRole("gridcell")[1] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${PROJECT}`));
  });

  it("stays where it is when the row of a project that's gone is clicked, and gives a row without requests no error rate", async () => {
    onPhone();
    signedIn();
    usage({ project: wrap([usageRow("prj_gone", { requests: 0, errors: 0 })]) });
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics/projects?${PERIOD}`);
    const table = await breakdown();
    await user.click(await within(table).findByText("prj_gone"));
    expect(router.state.location.pathname).toBe(`/orgs/${ORG}/analytics/projects`);
  });

  it("puts a service account's project under its name on a phone", async () => {
    onPhone();
    signedIn();
    on("GET", "orgs/:org/members", page([member()]));
    on("GET", "orgs/:org/service-accounts", page([serviceAccount()]));
    usage({ member: wrap([usageRow("service_account:sa_bot", { requests: 20 })]) });
    await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}`);
    const name = await within(await breakdown("Members")).findByText("Nightly bot (service account)");
    expect(name.parentElement).toHaveClass("flex-col");
    expect(within(name.parentElement as HTMLElement).getByText("Checkout assistant")).toBeInTheDocument();
  });

  it("sizes the number columns for German values, the errors for the widest it usually shows", async () => {
    signedIn();
    usage({ project: wrap([usageRow(PROJECT, { requests: 30, input_tokens: 137_400_000, output_tokens: 100_000 })]) });
    await renderApp(`/orgs/${ORG}/analytics/projects?${PERIOD}`, { locale: "de" });
    const table = await screen.findByLabelText("Projekte im Zeitraum", { selector: "[role=grid]" });
    await within(table).findByText("137,5 Mio.");
    const header = within(table).getAllByRole("row")[0] as HTMLElement;
    expect(header.style.gridTemplateColumns).toMatch(/^minmax\([^)]*\) 104px 104px 88px 96px 120px 104px /);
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

    fireEvent.click(await screen.findByRole("tab", { name: /^Cost(?! and)/ }));
    await waitFor(() => expect(chosenFigure()).toHaveTextContent(/£2\.06/));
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

    await waitFor(() => expect(chosenFigure()).toHaveTextContent("45"));
    await user.click(screen.getByRole("tab", { name: /^Cost(?! and)/ }));
    expect(chosenFigure()).toHaveTextContent("$2.75");
    await user.click(screen.getByRole("tab", { name: /^Requests/ }));

    const list = await screen.findByRole("list", { name: "Projects by requests" });
    await waitFor(() => expect(within(list).getAllByRole("link")).toHaveLength(3));
    const ranked = within(list).getAllByRole("link");
    // As many as before is no change, and a handful says nothing about one.
    expect(ranked[0]).toHaveTextContent(/Checkout assistant67%30$/);
    expect(ranked[1]).toHaveTextContent(/Support triage22%10$/);
    expect(ranked[2]).toHaveTextContent(/Old pilot11%5$/);

    const table = await breakdown();
    await within(table).findByRole("link", { name: "Checkout assistant" });
    const rows = within(table).getAllByRole("row").slice(1);
    expect(rows.map((r) => within(r).getAllByRole("gridcell")[0]?.textContent)).toEqual([
      "CCheckout assistant",
      "SSupport triage",
      "OOld pilotArchived",
      "Pproj_deleted",
    ]);
    const tile = (row: HTMLElement | undefined) => (row?.querySelector("[aria-hidden]") as HTMLElement | null)?.style.backgroundColor;
    expect(tile(rows[2])).toMatch(/^var\(--k-swatch-\d+\)$/);
    expect(new Set(rows.slice(0, 3).map(tile)).size).toBe(3);
    // Its share, how many failed and the rate.
    expect(rows[0]).toHaveTextContent("67%310%");
    expect(rows[2]).toHaveTextContent("11%5100%");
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
    await user.click(within(await screen.findByRole("list", { name: "Projects by requests" })).getByRole("link", { name: /Support triage/ }));
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/projects/${OTHER_PROJECT}`));
  });

  it("lists the models with the period in the URL", async () => {
    signedIn();
    usage({
      model: wrap([usageRow("openai/gpt-5-mini", { requests: 20 }), usageRow("unknown", { requests: 2 })]),
    });
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);
    await breakdown();
    await user.click(screen.getByRole("tab", { name: "Models" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ from: "2026-10-01", to: "2026-10-07" }));
    const table = await breakdown("Models");
    expect(await within(table).findByRole("columnheader", { name: "Models" })).toBeInTheDocument();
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
    await user.click(screen.getByRole("tab", { name: "Provider keys" }));
    const table = await breakdown("Provider keys");
    expect(await within(table).findByRole("columnheader", { name: "Provider keys" })).toBeInTheDocument();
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

  it("tells removed keys apart by their id on a phone too, and compares all time with nothing", async () => {
    onPhone();
    signedIn();
    on("GET", "orgs/:org/usage/span", { first_day: "2026-10-01", last_day: "2026-10-07" });
    usage({ billed_to: wrap([usageRow("cred_gone", { requests: 2 }), usageRow("cred_lost", { requests: 1 })]) });
    const files: Blob[] = [];
    vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    const { user } = await renderApp(`/orgs/${ORG}/analytics/provider-keys?period=all`);
    const table = await breakdown("Provider keys");
    const id = await within(table).findByText("cred_gone");
    expect(id.parentElement).toHaveClass("flex-col");
    expect(id.parentElement).toHaveTextContent("Removed key");
    await user.click(screen.getByRole("button", { name: "Download CSV" }));
    await waitFor(() => expect(files).toHaveLength(1));
    expect((await (files[0] as Blob).text()).split("\r\n")[0]).not.toContain("Change");
  });

  it("names members, former members and service accounts in the breakdown by member", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member(), member({ user: { id: "usr_grace", name: "Grace Hopper", email: "grace@example.com" } })]));
    on("GET", "orgs/:org/service-accounts", page([serviceAccount()]));
    usage({
      member: wrap([
        usageRow("user:usr_ada", { requests: 50 }),
        usageRow("user:usr_grace", { requests: 40 }),
        usageRow("user:usr_gone", { requests: 30 }),
        usageRow("service_account:sa_bot", { requests: 20 }),
        usageRow("service_account:sa_lost", { requests: 10 }),
      ]),
    });
    await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}`);
    const table = await breakdown("Members");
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
        "Nightly bot (service account)Checkout assistant",
        "Service accountsa_lost",
      ]),
    );
    expect((await within(table).findByText("Nightly bot (service account)")).closest("td, [role=cell]")?.querySelector("svg")).not.toBeNull();
    expect(within(table).getByRole("columnheader", { name: "Members" })).toBeInTheDocument();
    expect(requests("GET", ACCOUNTS).map((r) => r.query.get("ids"))).toEqual(["sa_bot,sa_lost"]);
    expect(requests("GET", "orgs/:org/members").map((r) => r.query.get("ids"))).toEqual(["usr_ada,usr_grace,usr_gone"]);
  });

  it("sorts the breakdown by a number and downloads the rows as shown, named as in the table", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member()]));
    on("GET", "orgs/:org/service-accounts", page([serviceAccount()]));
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
    expect(project[0]).toBe("Projects,Id,Requests,Failed,Tokens,Cost (USD),Cache hit,Change,Share,Error rate,Avg tokens,Avg cost");
    expect(project.slice(1).map((l) => l.split(",").slice(0, 6).join(","))).toEqual(
      desc
        ? ["proj_gone,proj_gone,5,0,150,9", `Checkout assistant,${PROJECT},50,0,150,1`]
        : [`Checkout assistant,${PROJECT},50,0,150,1`, "proj_gone,proj_gone,5,0,150,9"],
    );

    await user.click(screen.getByRole("tab", { name: "Models" }));
    await waitFor(() => expect(router.state.location.pathname).toMatch(/models$/));
    await within(await breakdown("Models")).findByText("gpt-5");
    await user.click(screen.getByRole("button", { name: "Download CSV" }));
    expect((await csv(1)).slice(1).map((l) => l.split(",")[0])).toEqual(expect.arrayContaining(["gpt-5", "No model"]));

    await user.click(screen.getByRole("tab", { name: "Members" }));
    await within(await breakdown("Members")).findByText("Nightly bot (service account)");
    await user.click(screen.getByRole("button", { name: "Download CSV" }));
    expect((await csv(2)).slice(1).map((l) => l.split(",")[0])).toEqual(
      expect.arrayContaining(["Ada Okafor", "Former member", "Nightly bot (service account)", "Service account"]),
    );
    created.mockRestore();
    click.mockRestore();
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
    expect(requests("GET", ACCOUNTS)).toHaveLength(0);
  });

  it("settles after the members were shown, also for another period, and looks for no service accounts again", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member()]));
    on("GET", ACCOUNTS, page([serviceAccount()]));
    usage({ project: wrap([usageRow(PROJECT, { requests: 7 })]), member: wrap([usageRow("service_account:sa_bot", { requests: 7 })]) });
    const { router } = await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}`);
    await waitFor(() => expect(requests("GET", ACCOUNTS).length).toBeGreaterThan(0));
    await waitFor(() => expect(queryClient.isFetching()).toBe(0));
    const asked = requests("GET", ACCOUNTS).length;
    await queryClient.invalidateQueries({ refetchType: "none" });
    await act(() => router.navigate({ href: `/orgs/${ORG}/analytics?${PERIOD}` }));
    await act(() => router.navigate({ href: `/orgs/${ORG}/analytics?from=2026-10-02&to=2026-10-08` }));
    await waitFor(() => expect(usageQueries().some((q) => q.from === "2026-10-02")).toBe(true));
    await waitFor(() => expect(queryClient.isFetching()).toBe(0));
    expect(document.querySelector("main [aria-busy=true]")).toBeNull();
    expect(requests("GET", ACCOUNTS)).toHaveLength(asked);
  });

  it("asks for no service accounts when only people made requests", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member()]));
    usage({ member: wrap([usageRow("user:usr_ada", { requests: 5 })]) });
    await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}`);
    const table = await breakdown("Members");
    expect(await within(table).findByText("Ada Okafor (you)")).toBeInTheDocument();
    expect(requests("GET", ACCOUNTS)).toHaveLength(0);
  });

  it("names a service account by id when its project's accounts couldn't load", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member()]));
    on("GET", ACCOUNTS, apiError(403, "forbidden", "The gateway failed."));
    usage({ member: wrap([usageRow("service_account:sa_bot", { requests: 20 })]) });
    await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}`);
    const table = await breakdown("Members");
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
    await user.click(screen.getByRole("tab", { name: "Members" }));
    const ada = await within(await breakdown("Members")).findByText("Ada Okafor (you)");
    expect(ada.closest("[role=row]")?.querySelector('img[src="/avatars/ada.webp"]')).not.toBeNull();
  });

  it("orders rows with as many requests by name", async () => {
    signedIn();
    usage({ model: wrap([usageRow("openai/gpt-5-mini", { requests: 20 }), usageRow("anthropic/claude-haiku", { requests: 20 })]) });
    await renderApp(`/orgs/${ORG}/analytics/models?${PERIOD}`);
    const table = await breakdown("Models");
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
    expect(high).toHaveTextContent(/Gemini 4 Carbon \(high\)(?!gemini)/);
    expect(carbon).toHaveTextContent(/Gemini 4 Carbon(?! \(|gemini)/);
    expect(house).toHaveTextContent(/^house-model/);
    expect(oss).toHaveTextContent(/^gpt-oss-120b(?!gpt)/);
    expect(unnamedProvider).toHaveTextContent(/^GPT OSS 20B(?!gpt)/);
    expect(unnamedProvider?.querySelector("[role=img]")).toBeNull();

    await breakdown();
    fireEvent.click(screen.getByRole("tab", { name: "Models" }));
    await waitFor(() => {
      const table = screen.getByLabelText("Models in the period", { selector: "[role=grid], [role=table]" });
      expect(within(table).getByText("Gemini 4 Carbon (high)")).toBeInTheDocument();
      expect(within(table).queryByText("gemini-4-carbon-high")).toBeNull();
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
    await breakdown();
    const table = () => screen.getByLabelText("Projects in the period", { selector: "[role=grid], [role=table]" });
    await waitFor(() => expect(within(table()).getByText(PROJECT)).toBeInTheDocument());
    expect(within(table()).queryByRole("link", { name: "Checkout assistant" })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole("tab", { name: "Overview" }));
    expect((await screen.findAllByText(PROJECT)).length).toBeGreaterThan(0);
  });

  it("labels members by id when the person can't see the member list", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "members.view"));
    usage({ member: wrap([usageRow("user:usr_grace", { requests: 4 })]) });
    await renderApp(`/orgs/${ORG}/analytics/members?${PERIOD}`);
    const table = await breakdown("Members");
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
    await user.click(screen.getByRole("tab", { name: "Models" }));
    const models = await breakdown("Models");
    expect(await within(models).findByText("Couldn't load these rows")).toBeInTheDocument();
    expect(await notifications().findAllByText("The breakdown can't group by model yet.")).not.toHaveLength(0);
    usage({ model: wrap([usageRow("openai/gpt-5.4-mini", { requests: 9 })]) });
    await user.click(within(models).getByRole("button", { name: "Try again" }));
    expect(await within(models).findByText("gpt-5.4-mini")).toBeInTheDocument();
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
    expect(chosenFigure()).toHaveTextContent("12");
  });

  it("leaves out costs for people who can't see them", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "costs.org.view"));
    usage({ project: wrap([usageRow(PROJECT, { requests: 3, cost: "1.00" })]) });
    await renderApp(`/orgs/${ORG}/analytics?${PERIOD}`);
    const table = await breakdown();
    await within(table).findByRole("link", { name: "Checkout assistant" });
    expect(within(table).queryByRole("columnheader", { name: "Cost" })).not.toBeInTheDocument();
    expect(screen.queryAllByText("Cost by project")).toHaveLength(0);
    expect(table).not.toHaveTextContent("$1.00");
    const files: Blob[] = [];
    const created = vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    await userEvent.click(screen.getByRole("button", { name: "Download CSV" }));
    expect((await (files[0] as Blob).text()).split("\r\n")[0]).toBe("Projects,Id,Requests,Failed,Tokens,Cache hit,Change,Share,Error rate,Avg tokens");
    created.mockRestore();
    click.mockRestore();
  });

  it("spans the empty breakdown across the columns without costs", async () => {
    withRights(ALL_ORG_RIGHTS.filter((r) => r !== "costs.org.view"));
    usage({});
    await renderApp(`/orgs/${ORG}/analytics/models?${PERIOD}`);
    const table = await breakdown("Models");
    const empty = await within(table).findByText("No requests in this period");
    expect(empty.closest("[role=cell]")).toHaveAttribute("aria-colspan", "10");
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
    const { user, router } = await renderApp(`/orgs/${ORG}/analytics/models?${PERIOD}`);
    await breakdown("Models");
    await user.click(screen.getByRole("button", { description: "Period" }));
    await user.click(await screen.findByRole("option", { name: "Last 7 days" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ period: "7d" }));
  });

  it.each([
    ["&by=project", "projects"],
    ["&by=model", "models"],
    ["&by=member", "members"],
    ["&by=billed_to", "provider-keys"],
    ["", "provider-keys"],
  ])("leads an old address of the breakdown (%s) to its tab, with its period and figure, and Back past it", async (by, view) => {
    signedIn();
    usage({});
    const { router } = await renderApp(`/orgs/${ORG}/analytics/reliability?${PERIOD}`);
    await router.navigate({ href: `/orgs/${ORG}/analytics/breakdown?${PERIOD}${by}&metric=tokens` });
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/analytics/${view}`));
    expect(router.state.location.search).toEqual({ from: "2026-10-01", to: "2026-10-07", metric: "tokens" });
    router.history.back();
    await waitFor(() => expect(router.state.location.pathname).toBe(`/orgs/${ORG}/analytics/reliability`));
  });
});
