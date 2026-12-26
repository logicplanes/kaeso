import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, onTestFinished, vi } from "vitest";
import { ORG, PROJECT, USER, membership, org, providers, signedIn, whoAmI, without } from "~/test/fixtures";
import { credential, hoverReason, notifications } from "~/test/fixtures/org";
import { apiKey, catalogueModel, limit, projectData, projectMember, projectPath, serviceAccount } from "~/test/fixtures/project";
import { methods } from "~/test/fixtures/public";
import { apiError, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import type { LimitView } from "~/api/generated/types";

const LIMITS = "orgs/:org/projects/:project/limits";
const ONE_LIMIT = "orgs/:org/projects/:project/limits/:limit";
const cells = () => screen.getAllByRole("gridcell").map((c) => c.textContent);

const everyLevel = () => [
  limit(),
  limit({
    id: "lim_rate",
    level: "member",
    kind: "request_rate",
    period: "minute",
    amount: "60",
    used: "3",
    resets_at: null,
    alert_thresholds: [],
    subject: { type: "user", id: "usr_grace" },
  }),
  limit({
    id: "lim_sa",
    level: "member",
    kind: "token_budget",
    period: "total",
    amount: "100000",
    used: null,
    hard: false,
    resets_at: null,
    subject: { type: "service_account", id: "sa_deploy" },
  }),
  limit({
    id: "lim_key",
    level: "key",
    kind: "token_rate",
    period: "minute",
    amount: "1000",
    used: "0",
    subject: { type: "key", id: "key_web" },
    model: "cm_sonnet",
    models: ["cm_sonnet"],
  }),
  limit({ id: "lim_gone", level: "key", kind: "spend_budget", amount: "0", subject: { type: "key", id: "key_gone" } }),
];

function stubProject(overrides: Parameters<typeof projectData>[0] = {}) {
  projectData({
    members: [projectMember()],
    accounts: [serviceAccount()],
    keys: [apiKey()],
    models: [catalogueModel()],
    limits: everyLevel(),
    ...overrides,
  });
}

describe("LimitsPage", () => {
  it("groups the limits by level and names who each applies to", async () => {
    signedIn();
    stubProject();
    await renderApp(projectPath("limits"));

    expect(await screen.findByText("Grace Hopper")).toBeInTheDocument();
    expect(cells()).toEqual([
      "Project1",
      expect.stringMatching(/^Spend budgetHardPer month · All models\$12\.50 of \$50\.0025%Resets /),
      "Members and service accounts2",
      "Grace HopperHardRequest rate · Per minute · All models3 of 605%Last minute",
      "ci-deploy (service account)SoftToken budget · In total · All models0 of 100K0 of 100,0000%Never resets",
      "Keys2",
      "checkout-webHardClaude Sonnet 4.5Token rate · Per minuteClaude Sonnet 4.50 of 1K0 of 1,0000%Last minute",
      expect.stringMatching(/^key_goneHardSpend budget · Per month · All models\$12\.50 of \$0\.00Resets /),
    ]);
  });

  it("cuts a limit's period and scope with an ellipsis when the row is short of room", async () => {
    signedIn();
    stubProject();
    await renderApp(projectPath("limits"));
    // Its words sit in a line as wide as the room, which can cut them with "…"; an inline box took its words' width and was
    // clipped mid-letter ("All moc").
    const words = await screen.findByText("Request rate · Per minute · All models");
    expect(words).toHaveClass("min-w-0", "truncate");
    expect(words.parentElement).toHaveClass("flex", "min-w-0");
    expect(words.parentElement).not.toHaveClass("inline-flex");
  });

  it("on a phone, puts the meter under its figure and names Agent protection by an icon", async () => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(max-width: 639px)",
      media: query,
      addEventListener() {},
      removeEventListener() {},
      addListener() {},
      removeListener() {},
    }));
    onTestFinished(() => void vi.unstubAllGlobals());
    signedIn();
    stubProject();
    await renderApp(projectPath("limits"));
    const [meter] = await screen.findAllByRole("meter", { name: "Spend budget use" });
    expect(meter?.parentElement?.previousElementSibling).toHaveTextContent("$12.50 of $50.0025%");
    expect(screen.getByRole("button", { name: "Agent protection" })).not.toHaveTextContent("Agent protection");
  });

  it("notes the part of a budget's use that sources reported", async () => {
    signedIn();
    stubProject({ limits: [limit({ used: "12.5", observed: "4", amount: "50" }), limit({ id: "lim_none", observed: "0" })] });
    await renderApp(projectPath("limits"));
    expect(await screen.findByText(/\$4\.00 reported by sources/)).toBeInTheDocument();
    expect(screen.getAllByText(/reported by sources/)).toHaveLength(1);
  });

  it("keeps only sharing and adding in its header, so a phone fits them beside the title, and sorts from the toolbar under it", async () => {
    signedIn();
    stubProject();
    await renderApp(projectPath("limits"), { locale: "de" });

    const add = await screen.findByRole("button", { name: "Limit hinzufügen" });
    const actions = add.parentElement as HTMLElement;
    expect(within(actions).getAllByRole("button")).toHaveLength(2);
    expect(actions).not.toContainElement(screen.getByRole("combobox", { name: "Sortieren" }));
    expect(screen.getByRole("toolbar", { name: "Limits filtern" })).toContainElement(screen.getByRole("combobox", { name: "Sortieren" }));
  });

  it("lines the meters up on one edge and lets a longer figure or reset text grow away from its meter", async () => {
    signedIn();
    stubProject();
    await renderApp(projectPath("limits"));

    await screen.findByText("Grace Hopper");
    const rows = screen.getAllByRole("gridcell").filter((c) => c.querySelector('[role="meter"], [role="progressbar"]'));
    expect(rows).toHaveLength(5);
    for (const row of rows) {
      const figure = within(row)
        .getAllByText(/ of /)
        .map((el) => el.closest(".tabular"))
        .find(Boolean);
      expect(figure).toHaveClass("md:text-right", "md:whitespace-nowrap");
      expect(figure?.className).not.toMatch(/(^|\s)(md:)?w-\d/);
      expect(within(row).getByRole("meter").parentElement).toHaveClass("w-64", "xl:w-200");
      expect(
        within(row)
          .getByText(/^(Last minute|Never resets|Resets )/)
          .closest("span.flex"),
      ).toHaveClass("md:min-w-120", "justify-end");
    }
  });

  it("gives the longer German reset texts a wider column", async () => {
    signedIn();
    stubProject();
    await renderApp(projectPath("limits"), { locale: "de" });

    const reset = await screen.findAllByText(/zurückgesetzt$/);
    expect(reset.length).toBeGreaterThan(0);
    for (const text of reset) expect(text).toHaveClass("xl:min-w-180");
  });

  it("writes large counts short, with the exact count in a tooltip and for screen readers, and keeps money exact", async () => {
    signedIn();
    stubProject({
      limits: [
        limit({ id: "lim_tokens", kind: "token_budget", period: "day", amount: "100000000", used: "10624184" }),
        limit({ id: "lim_spend", kind: "spend_budget", period: "total", amount: "1000000000", used: "123456789.12", resets_at: null }),
        limit({ id: "lim_rate", kind: "request_rate", period: "minute", amount: "30", used: "0", resets_at: null, alert_thresholds: [] }),
      ],
    });
    const { user } = await renderApp(projectPath("limits"));

    const short = await screen.findByText("10.6M of 100M");
    expect(short).toHaveAttribute("aria-hidden", "true");
    expect(screen.getByText("10,624,184 of 100,000,000")).toBeInTheDocument();
    expect(screen.getByText("$123,456,789.12 of $1,000,000,000.00")).toBeInTheDocument();
    expect(screen.getByText("0 of 30")).toBeInTheDocument();
    await user.hover(short);
    expect(await screen.findByRole("tooltip")).toHaveTextContent("10,624,184 of 100,000,000");
  });

  it("cuts a long name short and shows it whole on hover", async () => {
    // The test DOM's ResizeObserver never reports; without one, cut-off text measures itself as it mounts.
    vi.stubGlobal("ResizeObserver", undefined);
    const width = vi.spyOn(HTMLElement.prototype, "scrollWidth", "get").mockReturnValue(400);
    vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(120);
    try {
      signedIn();
      const name = "Checkout production, EU region, primary storefront";
      stubProject({ keys: [apiKey({ name })], limits: [limit({ id: "lim_key", level: "key", subject: { type: "key", id: "key_web" } })] });
      const { user } = await renderApp(projectPath("limits?level=key"));

      const title = await screen.findByText(name, { selector: ".truncate" });
      await user.hover(title);
      expect(await screen.findByRole("tooltip")).toHaveTextContent(name);
    } finally {
      width.mockRestore();
      vi.restoreAllMocks();
      vi.unstubAllGlobals();
    }
  });

  it("lists a limit on an archived key last, marked as no longer applying", async () => {
    signedIn();
    stubProject({
      keys: [apiKey(), apiKey({ id: "key_old", name: "old-batch", state: "archived" })],
      limits: [
        limit({ id: "lim_old", level: "key", kind: "spend_budget", amount: "20", subject: { type: "key", id: "key_old" } }),
        limit({ id: "lim_key", level: "key", kind: "token_rate", period: "minute", amount: "1000", used: "0", subject: { type: "key", id: "key_web" } }),
      ],
    });
    const { user } = await renderApp(projectPath("limits?level=key"));

    expect(await screen.findByText("old-batch")).toBeInTheDocument();
    const rows = cells().filter((c) => c !== "Keys2");
    expect(rows[0]).toMatch(/^checkout-web/);
    expect(rows[1]).toMatch(/^old-batchHardKey archived/);
    expect(rows[0]).not.toContain("Key archived");
    await hoverReason(user, screen.getByText("Key archived"), "The key is archived, so this limit no longer applies to any request.");
  });

  it("shows one level from the URL and switches levels with the tabs", async () => {
    signedIn();
    stubProject();
    const { user, router } = await renderApp(projectPath("limits?level=member"));

    expect(await screen.findByText("Grace Hopper")).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Members" })).toHaveAttribute("aria-selected", "true");
    expect(screen.queryByText("Spend budget")).not.toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Keys" }));
    expect(await screen.findByText("checkout-web")).toBeInTheDocument();
    expect(router.state.location.search).toEqual({ level: "key" });
    await user.click(screen.getByRole("tab", { name: "All" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    expect(await screen.findByText("Grace Hopper")).toBeInTheDocument();
  });

  it("says when a level has no limits yet", async () => {
    signedIn();
    stubProject({ limits: [] });
    const { user } = await renderApp(projectPath("limits?level=key"));

    expect(await screen.findByText("No key limits yet")).toBeInTheDocument();
    expect(screen.getByText("Add a spend budget or a rate limit for one key.")).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Project" }));
    expect(await screen.findByText("No project limits yet")).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Members" }));
    expect(await screen.findByText("No member limits yet")).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "All" }));
    expect(await screen.findByText("No limits yet")).toBeInTheDocument();
    expect(screen.getByText("Spend budgets and rate limits; a request must pass every one that applies.")).toBeInTheDocument();
  });

  it("offers to add the first limit from the empty state", async () => {
    signedIn();
    stubProject({ limits: [] });
    const { user } = await renderApp(projectPath("limits"));

    await screen.findByText("No limits yet");
    const buttons = screen.getAllByRole("button", { name: "Add limit" });
    expect(buttons).toHaveLength(1);
    expect(screen.getByRole("button", { name: "Share" })).toBeInTheDocument();
    await user.click(buttons[0] as HTMLElement);
    expect(await screen.findByRole("dialog", { name: /Add limit/ })).toBeInTheDocument();
  });

  it("asks before Escape loses a budget that was entered", async () => {
    signedIn();
    stubProject({ limits: [] });
    const { user } = await renderApp(projectPath("limits?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Add limit/ });
    await user.type(await within(dialog).findByRole("spinbutton", { name: "Amount" }), "25");
    await user.keyboard("{Escape}");
    const question = await screen.findByRole("alertdialog", { name: "Close without saving?" });
    await user.click(within(question).getByRole("button", { name: "Go back" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(within(dialog).getByRole("spinbutton", { name: "Amount" })).toHaveValue("25");
  });

  it("adds a project spend budget", async () => {
    signedIn();
    stubProject({ limits: [] });
    on("POST", LIMITS, ({ body }: { body: Record<string, unknown> }) => limit({ ...body, id: "lim_new" } as never));
    const { user } = await renderApp(projectPath("limits?add=true"));

    const dialog = await screen.findByRole("dialog", { name: /Add limit/ });
    expect(within(dialog).getByText("A request passes its key's, its member's and the project's limits.")).toBeInTheDocument();
    await hoverReason(user, within(dialog).getByRole("button", { name: "Add limit" }), "Enter an amount");
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "25");
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));

    expect(await notifications().findByText("Added the monthly spend budget of 25 USD")).toBeInTheDocument();
    expect(requests("POST", LIMITS).map((r) => r.body)).toEqual([
      { level: "project", kind: "spend_budget", amount: "25", period: "month", hard: true, alert_thresholds: [50, 80, 100] },
    ]);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Add limit/ })).not.toBeInTheDocument());
  });

  it("shows the organization's limits that count the project, read-only, and keeps a new one within them", async () => {
    signedIn();
    stubProject({ limits: [] });
    on("GET", "orgs/:org/limits", ({ query }: { query: URLSearchParams }) =>
      page(
        query.get("project") === PROJECT
          ? [
              {
                id: "lim_org",
                kind: "spend_budget",
                models: [],
                providers: [],
                projects: [],
                period: "month",
                amount: "200",
                currency: "USD",
                hard: true,
                alert_thresholds: [80],
                used: "20",
                observed: null,
                resets_at: "2026-11-01T00:00:00Z",
                description: "monthly spend budget of 200 USD",
                created_at: "2026-10-01T10:00:00Z",
                updated_at: "2026-10-01T10:00:00Z",
                revision: 1,
              },
              {
                id: "lim_org_rate",
                kind: "request_rate",
                models: [],
                providers: ["anthropic"],
                projects: [],
                period: "minute",
                amount: "60",
                currency: null,
                hard: true,
                alert_thresholds: [],
                used: "0",
                observed: null,
                resets_at: null,
                description: "request rate of 60 requests per minute",
                created_at: "2026-10-01T10:00:00Z",
                updated_at: "2026-10-01T10:00:00Z",
                revision: 1,
              },
            ]
          : [],
      ),
    );
    const { user } = await renderApp(projectPath("limits"));
    const grid = await screen.findByRole("grid", { name: "Limits" });
    await waitFor(() => expect(within(grid).getAllByRole("gridcell").length).toBeGreaterThan(1));
    const row = within(grid).getAllByRole("gridcell")[1] as HTMLElement;
    expect(row).toHaveTextContent(/^Spend budgetHardPer month · All models/);
    expect(row).toHaveTextContent("$20.00 of $200.00");
    expect(within(grid).getAllByRole("gridcell")[2]).toHaveTextContent(/^Request rateHardAnthropicPer minute/);
    expect(within(row).getByRole("link", { name: "Change the monthly spend budget of 200 USD in the organization's settings" })).toHaveAttribute(
      "href",
      `/settings/orgs/${ORG}/limits`,
    );
    expect(screen.getAllByRole("gridcell")[0]).toHaveTextContent("Organization2");

    await user.click(screen.getAllByRole("button", { name: "Add limit" })[0] as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: /Add limit/ });
    await user.type(await within(dialog).findByRole("spinbutton", { name: "Amount" }), "300");
    await hoverReason(
      user,
      within(dialog).getByRole("button", { name: "Add limit" }),
      "Higher than the organization's monthly spend budget of 200 USD; a lower level can't be higher than the one above it",
    );
  });

  it("puts the organization's fullest limit first under Most used", async () => {
    signedIn();
    stubProject({ limits: [] });
    const orgLimit = (id: string, kind: "spend_budget" | "request_rate", amount: string, used: string) => ({
      id,
      kind,
      models: [],
      providers: [],
      projects: [],
      period: kind === "spend_budget" ? "month" : "minute",
      amount,
      currency: kind === "spend_budget" ? "USD" : null,
      hard: true,
      alert_thresholds: [],
      used,
      observed: null,
      resets_at: null,
      description: id,
      created_at: "2026-10-01T10:00:00Z",
      updated_at: "2026-10-01T10:00:00Z",
      revision: 1,
    });
    on("GET", "orgs/:org/limits", () => page([orgLimit("lim_org", "spend_budget", "200", "20"), orgLimit("lim_org_rate", "request_rate", "60", "54")]));
    await renderApp(projectPath("limits?sort=used"));

    const grid = await screen.findByRole("grid", { name: "Limits" });
    await waitFor(() => expect(within(grid).getAllByRole("gridcell").length).toBeGreaterThan(2));
    expect(within(grid).getAllByRole("gridcell")[0]).toHaveTextContent("Organization2");
    expect(within(grid).getAllByRole("gridcell")[1]).toHaveTextContent(/^Request rateHard/);
    expect(within(grid).getAllByRole("gridcell")[2]).toHaveTextContent(/^Spend budgetHard/);
  });

  it("adds a member rate limit for one model and refuses a budget above the project's", async () => {
    signedIn();
    stubProject({ limits: [limit({ amount: "50" })] });
    on("POST", LIMITS, ({ body }: { body: Record<string, unknown> }) => limit({ ...body, id: "lim_new", level: "member" } as never));
    const { user } = await renderApp(projectPath("limits?level=member&add=true"));

    const dialog = await screen.findByRole("dialog", { name: /Add limit/ });
    expect(within(dialog).getByRole("radio", { name: "Member" })).toHaveAttribute("aria-checked", "true");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Add limit" }), "Choose a member or service account");
    await user.click(within(dialog).getByRole("combobox", { name: "Member or service account" }));
    expect(await screen.findByRole("option", { name: /ci-deploy/ })).toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: /Grace Hopper/ }));

    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "80");
    await hoverReason(
      user,
      within(dialog).getByRole("button", { name: "Add limit" }),
      "Higher than the project's monthly spend budget of 50 USD; a lower level can't be higher than the one above it",
    );
    await user.click(within(dialog).getByRole("combobox", { name: "What it limits" }));
    await user.click(await screen.findByRole("option", { name: /Request rate/ }));
    expect(within(dialog).getByText("Counted over a sliding minute; requests above it are refused.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /Claude Sonnet 4.5/ }));
    await user.keyboard("{Escape}");
    expect(within(dialog).getByText("Up to 80 requests a minute to Claude Sonnet 4.5.")).toBeInTheDocument();
    expect(within(dialog).queryByRole("textbox", { name: "Alert at" })).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));

    expect(await notifications().findByText("Added the request rate of 80 requests per minute")).toBeInTheDocument();
    expect(requests("POST", LIMITS).map((r) => r.body)).toEqual([
      { level: "member", user: "usr_grace", kind: "request_rate", amount: "80", period: "minute", models: ["cm_sonnet"], hard: true, alert_thresholds: [] },
    ]);
  });

  it("says that only webhooks get a budget's alerts where the install sends no email", async () => {
    signedIn();
    on("GET", "auth/methods", methods({ sends_email: false }));
    stubProject({ limits: [] });
    const { user } = await renderApp(projectPath("limits?add=true"));
    const dialog = await screen.findByRole("dialog", { name: "Add limit" });
    await user.click(within(dialog).getByRole("button", { name: /^More options/ }));
    expect(await within(dialog).findByText("Percent of the amount; this install sends no email, so only webhooks get them.")).toBeInTheDocument();
  });

  it("adds a soft daily token budget for a service account", async () => {
    signedIn();
    stubProject({ limits: [] });
    on("POST", LIMITS, ({ body }: { body: Record<string, unknown> }) => limit({ ...body, id: "lim_new", level: "member" } as never));
    const { user } = await renderApp(projectPath("limits?add=true"));

    const dialog = await screen.findByRole("dialog", { name: /Add limit/ });
    await user.click(within(dialog).getByRole("radio", { name: "Member" }));
    await user.click(within(dialog).getByRole("combobox", { name: "Member or service account" }));
    await user.click(await screen.findByRole("option", { name: /ci-deploy/ }));
    await user.click(within(dialog).getByRole("combobox", { name: "What it limits" }));
    await user.click(await screen.findByRole("option", { name: /Token budget/ }));
    await user.click(within(dialog).getByRole("combobox", { name: "Period" }));
    await user.click(await screen.findByRole("option", { name: /^Day/ }));
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "1.5");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Add limit" }), "Requests and tokens are whole numbers.");
    await user.clear(within(dialog).getByRole("spinbutton", { name: "Amount" }));
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "5000");
    expect(within(dialog).getByText("A hard budget: requests are refused once it is used up.")).toBeInTheDocument();
    const hard = within(dialog).getByRole("switch", { name: "Refuse requests when used up" });
    await user.click(hard);
    expect(within(dialog).getByText("Alerts only: requests continue past it.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "More options Alerts at 50, 80, 100%" }));
    await user.type(within(dialog).getByRole("textbox", { name: "Alert at" }), "25{Enter}");
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));

    expect(await notifications().findByText("Added the daily token budget of 5,000 tokens")).toBeInTheDocument();
    expect(requests("POST", LIMITS).map((r) => r.body)).toEqual([
      { level: "member", service_account: "sa_deploy", kind: "token_budget", amount: "5000", period: "day", hard: false, alert_thresholds: [25, 50, 80, 100] },
    ]);
  });

  it("adds a tool call budget and a spend budget for each agent session", async () => {
    signedIn();
    stubProject({ limits: [] });
    on("POST", LIMITS, ({ body }: { body: Record<string, unknown> }) => limit({ ...body, id: "lim_new" } as never));
    const { user } = await renderApp(projectPath("limits?add=true"));

    const dialog = await screen.findByRole("dialog", { name: /Add limit/ });
    await user.click(within(dialog).getByRole("combobox", { name: "What it limits" }));
    await user.click(await screen.findByRole("option", { name: /Tool call budget/ }));
    expect(within(dialog).queryByRole("combobox", { name: "Period" }), "it always counts one session").not.toBeInTheDocument();
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "300");
    expect(within(dialog).getByText("Counted for each agent session on its own.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "More options No alerts" }));
    expect(within(dialog).getByText("Percent of the amount; at most one alert an hour, whichever session crosses it.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));

    expect(await notifications().findByText("Added the tool call budget of 300 tool calls per session")).toBeInTheDocument();
    expect(requests("POST", LIMITS).map((r) => r.body)).toEqual([
      { level: "project", kind: "tool_call_budget", amount: "300", period: "session", hard: true, alert_thresholds: [] },
    ]);
  });

  it("counts a spend budget per agent session as its period, without the alerts of a month", async () => {
    signedIn();
    stubProject({ limits: [] });
    on("POST", LIMITS, ({ body }: { body: Record<string, unknown> }) => limit({ ...body, id: "lim_new" } as never));
    const { user } = await renderApp(projectPath("limits?add=true"));

    const dialog = await screen.findByRole("dialog", { name: /Add limit/ });
    const period = within(dialog).getByRole("combobox", { name: "Period" });
    const choose = async (name: RegExp) => {
      await user.click(period);
      await user.click(await screen.findByRole("option", { name }));
    };
    await choose(/^Agent session/);
    expect(within(dialog).getByRole("button", { name: "More options No alerts" })).toBeInTheDocument();
    await choose(/^Month/);
    expect(within(dialog).getByRole("button", { name: "More options Alerts at 50, 80, 100%" })).toBeInTheDocument();
    await choose(/^Agent session/);
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "5");
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));

    expect(await notifications().findByText("Added the spend budget of 5 USD per session")).toBeInTheDocument();
    expect(requests("POST", LIMITS).map((r) => r.body)).toEqual([
      { level: "project", kind: "spend_budget", amount: "5", period: "session", hard: true, alert_thresholds: [] },
    ]);
  });

  it("lists a session's limit by its amount per session, without a meter of use", async () => {
    signedIn();
    stubProject({
      limits: [
        limit({
          id: "lim_session",
          period: "session",
          amount: "5",
          used: null,
          resets_at: null,
          window_start: null,
          description: "spend budget of 5 USD per session",
        }),
        limit({ id: "lim_minutes", kind: "duration", period: "session", amount: "120", used: null, resets_at: null, window_start: null, currency: null }),
      ],
    });
    await renderApp(projectPath("limits"));

    expect(await screen.findByText("Duration")).toBeInTheDocument();
    expect(cells()).toEqual([
      "Project2",
      "Spend budgetHardPer session · All models$5.00 per sessionEach session on its own",
      "DurationHardPer session · All models120 min per sessionEach session on its own",
    ]);
    expect(screen.queryAllByRole("meter")).toEqual([]);
  });

  it("adds a key limit checked against the key owner's limits", async () => {
    signedIn();
    stubProject({
      keys: [
        apiKey(),
        apiKey({ id: "key_sa", name: "deploy-key", principal: { kind: "service_account", id: "sa_deploy" } }),
        apiKey({ id: "key_old", name: "old-key", state: "archived" }),
      ],
      limits: [limit({ id: "lim_sa", level: "member", amount: "10", subject: { type: "service_account", id: "sa_deploy" } })],
    });
    const { user } = await renderApp(projectPath("limits?level=key&add=true"));

    const dialog = await screen.findByRole("dialog", { name: /Add limit/ });
    await hoverReason(user, within(dialog).getByRole("button", { name: "Add limit" }), "Choose a key");
    await user.click(within(dialog).getByRole("combobox", { name: "Key" }));
    expect(await screen.findByRole("option", { name: /checkout-web/ })).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: /old-key/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: /deploy-key/ }));
    await waitFor(() =>
      expect(requests("GET", LIMITS).map((r) => Object.fromEntries(r.query))).toContainEqual({ level: "member", service_account: "sa_deploy" }),
    );
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "20");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Add limit" }), /Higher than the member's monthly spend budget of 10 USD/);
    expect(requests("POST", LIMITS)).toHaveLength(0);
  });

  it("opens adding from the header and the shortcut, and closes it with Escape", async () => {
    signedIn();
    stubProject();
    const { user } = await renderApp(projectPath("limits"));

    await screen.findByText("Grace Hopper");
    await user.click(screen.getByRole("button", { name: "Add limit" }));
    expect(await screen.findByRole("dialog", { name: /Add limit/ })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Add limit/ })).not.toBeInTheDocument());
    await user.keyboard("c");
    expect(await screen.findByRole("dialog", { name: /Add limit/ })).toBeInTheDocument();
  });

  it("checks a key limit against the limits of the person whose key it is", async () => {
    signedIn();
    stubProject({ members: [projectMember({ user: { email: null } })], limits: [] });
    const { user } = await renderApp(projectPath("limits?level=member&add=true"));

    const dialog = await screen.findByRole("dialog", { name: /Add limit/ });
    await user.click(within(dialog).getByRole("combobox", { name: "Member or service account" }));
    expect(await screen.findByRole("option", { name: "Grace Hopper" })).toHaveTextContent(/^Grace Hopper$/);
    await user.keyboard("{Escape}");
    await user.click(within(dialog).getByRole("radio", { name: "Key" }));
    await user.click(within(dialog).getByRole("combobox", { name: "Key" }));
    await user.click(await screen.findByRole("option", { name: /checkout-web/ }));
    await waitFor(() => expect(requests("GET", LIMITS).map((r) => Object.fromEntries(r.query))).toContainEqual({ level: "member", user: USER }));
    const scope = within(dialog).getByRole("button", { name: /^Counts requests to/ });
    expect(scope).toHaveTextContent("Every provider and model");
    expect(within(dialog).queryByText(/^Counts requests to .*\.$/), "the field says it").not.toBeInTheDocument();
    await user.click(scope);
    await user.click(await screen.findByRole("option", { name: /Claude Sonnet 4.5/ }));
    expect(scope).toHaveTextContent("1 provider or model");
    expect(within(dialog).getByText("Counts requests to Claude Sonnet 4.5.")).toBeInTheDocument();
    await user.click(await screen.findByRole("option", { name: "Every provider and model" }));
    expect(scope).toHaveTextContent("Every provider and model");
  });

  it("finds any provider by search, also for someone who can't see the organization's keys", async () => {
    const rights = membership().rights.filter((r) => r !== "provider_credentials.view");
    signedIn({ session: whoAmI({ memberships: [membership({ rights })] }) });
    stubProject({ limits: [] });
    const { user } = await renderApp(projectPath("limits?add=true"));

    const dialog = await screen.findByRole("dialog", { name: /Add limit/ });
    await user.click(await within(dialog).findByRole("button", { name: /^Counts requests to/ }));
    const list = await screen.findByRole("listbox");
    expect(within(list).queryByRole("option", { name: /Eleven\s*Labs/ }), "only the catalogue's providers at first").not.toBeInTheDocument();
    await user.keyboard("eleven");
    expect(await within(list).findByRole("option", { name: /Eleven\s*Labs/ }), "a provider without a key or a model").toBeInTheDocument();
    expect(requests("GET", "orgs/:org/credentials")).toHaveLength(0);
  });

  it("offers a provider the organization reaches without a catalogue model, as voice listings reach ElevenLabs", async () => {
    signedIn();
    stubProject({ limits: [] });
    on("GET", "orgs/:org/credentials", { data: [credential({ id: "cred_voices", name: "Voices", provider: "elevenlabs" })] });
    on("GET", "orgs/:org/providers", page([...providers, { ...providers[0], id: "lab", name: "Lab", custom: true } as (typeof providers)[number]]));
    const { user } = await renderApp(projectPath("limits?add=true"));

    const dialog = await screen.findByRole("dialog", { name: /Add limit/ });
    await user.click(await within(dialog).findByRole("button", { name: /^Counts requests to/ }));
    const offered = await screen.findByRole("group", { name: "Providers" });
    expect(within(offered).getByRole("option", { name: /ElevenLabs/ })).toBeInTheDocument();
    expect(within(offered).getByRole("option", { name: /^Lab/ }), "a custom provider without models").toBeInTheDocument();
    expect(within(offered).getByRole("option", { name: /Anthropic/ }), "and the catalogue's providers").toBeInTheDocument();
  });

  it("shows the API's message when adding is refused", async () => {
    signedIn();
    stubProject({ limits: [] });
    on("POST", LIMITS, apiError(422, "invalid_request", "That limit already exists."));
    const { user } = await renderApp(projectPath("limits?add=true"));

    const dialog = await screen.findByRole("dialog", { name: /Add limit/ });
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "25{Enter}");
    expect((await notifications().findAllByText("That limit already exists.")).length).toBeGreaterThan(0);
    expect(screen.getByRole("dialog", { name: /Add limit/ })).toBeInTheDocument();
  });

  it("edits a limit from its row and from its menu", async () => {
    signedIn();
    stubProject();
    on("PATCH", ONE_LIMIT, ({ body }: { body: Record<string, unknown> }) => limit(body as never));
    const { user } = await renderApp(projectPath("limits"));

    await user.click(await screen.findByRole("gridcell", { name: /^Spend budget/ }));
    let dialog = await screen.findByRole("dialog", { name: "Edit limit" });
    const amount = within(dialog).getByRole("spinbutton", { name: "Amount" });
    await user.clear(amount);
    await user.type(amount, "75");
    await user.click(within(dialog).getByRole("button", { name: "Save limit" }));
    expect(await notifications().findByText("Limit saved")).toBeInTheDocument();
    expect(requests("PATCH", ONE_LIMIT).map((r) => [r.params.limit, r.headers.get("if-match"), r.body])).toEqual([
      ["lim_month", '"1"', { amount: "75", alert_thresholds: [80], models: [], providers: [], hard: true }],
    ]);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Edit limit" })).not.toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Actions for the request rate of 60 requests per minute" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    dialog = await screen.findByRole("dialog", { name: "Edit limit" });
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Edit limit" })).not.toBeInTheDocument());
  });

  it("says when someone else changed the limit meanwhile, and reloads the limits", async () => {
    signedIn();
    stubProject();
    on("PATCH", ONE_LIMIT, apiError(412, "conflict", "This limit was changed since you loaded it; reload it and try again."));
    const { user } = await renderApp(projectPath("limits"));

    await user.click(await screen.findByRole("gridcell", { name: /^Spend budget/ }));
    const dialog = await screen.findByRole("dialog", { name: "Edit limit" });
    const amount = within(dialog).getByRole("spinbutton", { name: "Amount" });
    await user.clear(amount);
    await user.type(amount, "75");
    const loads = requests("GET", LIMITS).length;
    await user.click(within(dialog).getByRole("button", { name: "Save limit" }));

    const toasts = notifications();
    expect(await toasts.findByText("This limit was changed since you loaded it; reload it and try again.")).toBeInTheDocument();
    expect(toasts.getByText("The latest version is loaded now.")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Edit limit" })).not.toBeInTheDocument());
    await waitFor(() => expect(requests("GET", LIMITS).length).toBeGreaterThan(loads));
  });

  it("keeps Remove waiting while a change to the limit is saved, so the two can't race", async () => {
    signedIn();
    stubProject();
    let respond: (body: unknown) => void = () => undefined;
    on("PATCH", ONE_LIMIT, ({ body }: { body: Record<string, unknown> }) => new Promise((resolve) => (respond = () => resolve(limit(body as never)))));
    const { user } = await renderApp(projectPath("limits"));
    await user.click(await screen.findByRole("gridcell", { name: /^Spend budget/ }));
    const dialog = await screen.findByRole("dialog", { name: "Edit limit" });
    const amount = within(dialog).getByRole("spinbutton", { name: "Amount" });
    await user.clear(amount);
    await user.type(amount, "75");
    await user.click(within(dialog).getByRole("button", { name: "Save limit" }));
    await waitFor(() => expect(requests("PATCH", ONE_LIMIT)).toHaveLength(1));
    expect(within(dialog).getByRole("button", { name: "Remove limit" })).toBeDisabled();
    await user.click(within(dialog).getByRole("button", { name: "Remove limit" }));
    expect(screen.queryByRole("alertdialog", { name: "Remove limit?" })).not.toBeInTheDocument();
    respond(null);
    expect(await notifications().findByText("Limit saved")).toBeInTheDocument();
    expect(requests("DELETE", ONE_LIMIT)).toHaveLength(0);
  });

  it("keeps the edit open when a change or removal is refused for another reason", async () => {
    signedIn();
    stubProject();
    on("PATCH", ONE_LIMIT, apiError(400, "invalid_request", "`amount` must be above zero.", { param: "amount" }));
    on("DELETE", ONE_LIMIT, apiError(403, "permission_denied", "You need the right `limits.manage` in this project; ask one of its admins for it."));
    const { user } = await renderApp(projectPath("limits"));

    await user.click(await screen.findByRole("gridcell", { name: /^Spend budget/ }));
    const dialog = await screen.findByRole("dialog", { name: "Edit limit" });
    const amount = within(dialog).getByRole("spinbutton", { name: "Amount" });
    await user.clear(amount);
    await user.type(amount, "75");
    await user.click(within(dialog).getByRole("button", { name: "Save limit" }));
    expect((await notifications().findByText("amount", { selector: "code" })).parentElement).toHaveTextContent(/^amount must be above zero\.$/);
    expect(screen.getByRole("dialog", { name: "Edit limit" })).toBeInTheDocument();

    await user.click(within(dialog).getByRole("button", { name: "Remove limit" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Remove limit?" });
    await user.click(within(confirm).getByRole("button", { name: "Remove limit" }));
    expect((await notifications().findByText("limits.manage", { selector: "code" })).parentElement).toHaveTextContent(
      /^You need the right limits\.manage in this project; ask one of its admins for it\.$/,
    );
    expect(requests("DELETE", ONE_LIMIT)).toHaveLength(1);
  });

  it("closes the removal when the limit changed meanwhile", async () => {
    signedIn();
    stubProject();
    on("DELETE", ONE_LIMIT, apiError(412, "conflict", "This limit was changed since you loaded it; reload it and try again."));
    const { user } = await renderApp(projectPath("limits"));

    await user.click(await screen.findByRole("button", { name: "Actions for the monthly spend budget of 50 USD" }));
    await user.click(await screen.findByRole("menuitem", { name: "Remove" }));
    const confirm = await screen.findByRole("alertdialog", { name: "Remove limit?" });
    await user.click(within(confirm).getByRole("button", { name: "Remove limit" }));
    expect(await notifications().findByText("This limit was changed since you loaded it; reload it and try again.")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("alertdialog", { name: "Remove limit?" })).not.toBeInTheDocument());
  });

  it("opens the removal fresh after a refused one, for the same limit or another", async () => {
    signedIn();
    stubProject();
    let respond: () => void = () => undefined;
    on("DELETE", ONE_LIMIT, () => new Promise((resolve) => (respond = () => resolve(apiError(409, "conflict", "The limit is being changed; try again.")))));
    const { user } = await renderApp(projectPath("limits"));

    await user.click(await screen.findByRole("button", { name: "Actions for the monthly spend budget of 50 USD" }));
    await user.click(await screen.findByRole("menuitem", { name: "Remove" }));
    let confirm = await screen.findByRole("alertdialog", { name: "Remove limit?" });
    await user.click(within(confirm).getByRole("button", { name: "Remove limit" }));
    await waitFor(() => expect(within(confirm).getByRole("button", { name: "Remove limit" })).toHaveAttribute("aria-busy", "true"));
    respond();
    expect(await notifications().findByText("The limit is being changed; try again.")).toBeInTheDocument();
    await waitFor(() => expect(within(confirm).getByRole("button", { name: "Cancel" })).toBeEnabled());
    await user.click(within(confirm).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Actions for the monthly spend budget of 50 USD" }));
    await user.click(await screen.findByRole("menuitem", { name: "Remove" }));
    confirm = await screen.findByRole("alertdialog", { name: "Remove limit?" });
    expect(within(confirm).getByRole("button", { name: "Remove limit" })).not.toHaveAttribute("aria-busy");
    expect(within(confirm).getByRole("button", { name: "Cancel" })).toBeEnabled();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());

    on("DELETE", ONE_LIMIT, () => undefined);
    await user.click(screen.getByRole("button", { name: "Actions for the request rate of 60 requests per minute" }));
    await user.click(await screen.findByRole("menuitem", { name: "Remove" }));
    confirm = await screen.findByRole("alertdialog", { name: "Remove limit?" });
    expect(confirm).toHaveTextContent(/The request rate of 60 requests per minute stops applying/);
    expect(within(confirm).getByRole("button", { name: "Remove limit" })).not.toHaveAttribute("aria-busy");
    await user.click(within(confirm).getByRole("button", { name: "Remove limit" }));
    expect(await notifications().findByText("Limit removed")).toBeInTheDocument();
    expect(requests("DELETE", ONE_LIMIT).map((r) => r.params.limit)).toEqual(["lim_month", "lim_rate"]);
  });

  it("removes a limit from its menu and from the edit dialog", async () => {
    signedIn();
    stubProject();
    on("DELETE", ONE_LIMIT, () => undefined);
    const { user } = await renderApp(projectPath("limits"));

    await user.click(await screen.findByRole("button", { name: "Actions for the monthly spend budget of 50 USD" }));
    await user.click(await screen.findByRole("menuitem", { name: "Remove" }));
    let confirm = await screen.findByRole("alertdialog", { name: "Remove limit?" });
    expect(confirm).toHaveTextContent("The monthly spend budget of 50 USD stops applying; the levels above it still do.");
    await user.click(within(confirm).getByRole("button", { name: "Remove limit" }));
    expect(await notifications().findByText("Limit removed")).toBeInTheDocument();
    expect(requests("DELETE", ONE_LIMIT).map((r) => [r.params.limit, r.headers.get("if-match")])).toEqual([["lim_month", '"1"']]);

    await user.click(screen.getByRole("gridcell", { name: /^Grace Hopper/ }));
    const dialog = await screen.findByRole("dialog", { name: "Edit limit" });
    await user.click(within(dialog).getByRole("button", { name: "Remove limit" }));
    confirm = await screen.findByRole("alertdialog", { name: "Remove limit?" });
    await user.click(within(confirm).getByRole("button", { name: "Remove limit" }));
    await waitFor(() => expect(requests("DELETE", ONE_LIMIT).map((r) => r.params.limit)).toEqual(["lim_month", "lim_rate"]));
  });

  it("shows limits read-only without the right to manage them", async () => {
    signedIn({ projectRights: without("limits.manage", "keys.all.view") });
    stubProject();
    const { user } = await renderApp(projectPath("limits"));

    expect(await screen.findByText("Grace Hopper")).toBeInTheDocument();
    expect(screen.getByText("key_web")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Actions for/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Add limit" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("gridcell", { name: /^Spend budget/ }));
    expect(screen.queryByRole("dialog", { name: "Edit limit" })).not.toBeInTheDocument();
  });

  it("offers no add button in the empty state without the right", async () => {
    signedIn({ projectRights: without("limits.manage") });
    stubProject({ limits: [] });
    await renderApp(projectPath("limits"));

    expect(await screen.findByText("No limits yet")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Add limit" })).not.toBeInTheDocument();
  });

  it("copies a key's budget to another key, asking only for the key and leaving out keys that have one like it", async () => {
    signedIn();
    stubProject({
      keys: [apiKey(), apiKey({ id: "key_ci", name: "ci-deploy" }), apiKey({ id: "key_taken", name: "taken-key" })],
      limits: [
        limit({
          id: "lim_web",
          level: "key",
          amount: "100",
          alert_thresholds: [50, 90],
          subject: { type: "key", id: "key_web" },
          description: "monthly spend budget of 100 USD",
        }),
        limit({ id: "lim_taken", level: "key", amount: "5", subject: { type: "key", id: "key_taken" }, description: "monthly spend budget of 5 USD" }),
      ],
    });
    on("POST", LIMITS, ({ body }: { body: Record<string, unknown> }) =>
      limit({ ...body, id: "lim_new", level: "key", description: "monthly spend budget of 100 USD" } as never),
    );
    const { user } = await renderApp(projectPath("limits"));

    await user.click(await screen.findByRole("button", { name: "Actions for the monthly spend budget of 100 USD" }));
    await user.click(await screen.findByRole("menuitem", { name: "Copy to…" }));
    const dialog = await screen.findByRole("dialog", { name: /Copy limit/ });
    expect(within(dialog).queryByRole("radiogroup", { name: "Applies to" })).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Key" }));
    expect(await screen.findByRole("option", { name: /ci-deploy/ })).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: /checkout-web/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("option", { name: /taken-key/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: /ci-deploy/ }));
    expect(await within(dialog).findByRole("spinbutton", { name: "Amount" })).toHaveValue("100");
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));

    expect(await notifications().findByText("Added the monthly spend budget of 100 USD")).toBeInTheDocument();
    expect(requests("POST", LIMITS).map((r) => r.body)).toEqual([
      { level: "key", key: "key_ci", kind: "spend_budget", amount: "100", period: "month", hard: true, alert_thresholds: [50, 90] },
    ]);
  });

  it("copies a member's rate to a service account, and offers no copy of a project limit", async () => {
    signedIn();
    stubProject({
      accounts: [serviceAccount(), serviceAccount({ id: "sa_bot", name: "triage-bot" })],
      limits: [
        ...everyLevel(),
        limit({ id: "lim_bot", level: "member", kind: "request_rate", period: "minute", amount: "5", subject: { type: "service_account", id: "sa_bot" } }),
      ],
    });
    on("POST", LIMITS, ({ body }: { body: Record<string, unknown> }) => limit({ ...body, id: "lim_new", level: "member" } as never));
    const { user } = await renderApp(projectPath("limits"));

    await user.click(await screen.findByRole("button", { name: "Actions for the monthly spend budget of 50 USD" }));
    expect(await screen.findByRole("menuitem", { name: "Edit" })).toBeInTheDocument();
    expect(screen.queryByRole("menuitem", { name: "Copy to…" })).not.toBeInTheDocument();
    await user.keyboard("{Escape}");

    await user.click(screen.getByRole("button", { name: "Actions for the request rate of 60 requests per minute" }));
    await user.click(await screen.findByRole("menuitem", { name: "Copy to…" }));
    const dialog = await screen.findByRole("dialog", { name: /Copy limit/ });
    await user.click(within(dialog).getByRole("combobox", { name: "Member or service account" }));
    expect(screen.queryByRole("option", { name: /Grace Hopper/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("option", { name: /triage-bot/ })).not.toBeInTheDocument();
    await user.click(await screen.findByRole("option", { name: /ci-deploy/ }));
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));
    await waitFor(() =>
      expect(requests("POST", LIMITS).map((r) => r.body)).toEqual([
        { level: "member", service_account: "sa_deploy", kind: "request_rate", amount: "60", period: "minute", hard: true, alert_thresholds: [] },
      ]),
    );
  });

  it("puts the fullest limit of each level first under Most used, kept in the address and across levels", async () => {
    signedIn();
    stubProject({
      keys: [apiKey(), apiKey({ id: "key_ci", name: "ci-deploy" }), apiKey({ id: "key_new", name: "new-key" })],
      limits: [
        limit({ id: "lim_a", level: "key", amount: "100", used: "10", subject: { type: "key", id: "key_web" }, description: "a" }),
        limit({ id: "lim_b", level: "key", amount: "100", used: null, subject: { type: "key", id: "key_new" }, description: "b" }),
        limit({ id: "lim_c", level: "key", amount: "100", used: "90", subject: { type: "key", id: "key_ci" }, description: "c" }),
        limit({ id: "lim_d", level: "key", amount: "0", used: "5", kind: "token_budget", subject: { type: "key", id: "key_web" }, description: "d" }),
      ],
    });
    const { user, router } = await renderApp(projectPath("limits?level=key&sort=used"));
    const titles = async () => {
      const grid = await screen.findByRole("grid", { name: "Limits" });
      return within(grid)
        .getAllByRole("gridcell")
        .map((r) => r.textContent ?? "")
        .filter((x) => x.includes("Resets"))
        .map((t) => (t.includes("ci-deploy") ? "ci" : t.includes("new-key") ? "new" : t.includes("Token budget") ? "tokens" : "web"));
    };
    expect(await titles()).toEqual(["ci", "web", "new", "tokens"]);
    expect(screen.getByRole("combobox", { name: "Sort" })).toHaveTextContent("Most used");

    await user.click(screen.getByRole("tab", { name: "All" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ sort: "used" }));
    await user.click(screen.getByRole("combobox", { name: "Sort" }));
    await user.click(await screen.findByRole("option", { name: "Level" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    expect(await titles()).toEqual(["web", "new", "ci", "tokens"]);
    await user.click(screen.getByRole("combobox", { name: "Sort" }));
    await user.click(await screen.findByRole("option", { name: "Most used" }));
    await waitFor(() => expect(router.state.location.search).toEqual({ sort: "used" }));
  });

  const scoped = () => [
    limit({ id: "lim_anthropic", amount: "200", providers: ["anthropic"], description: "monthly spend budget of 200 USD" }),
    limit({
      id: "lim_mixed",
      kind: "token_budget",
      amount: "1000",
      used: "10",
      providers: ["deepseek", "google", "openai"],
      models: ["cm_sonnet"],
      description: "monthly token budget of 1,000 tokens",
    }),
    limit({ id: "lim_all", kind: "request_rate", period: "minute", amount: "60", used: "1", resets_at: null, alert_thresholds: [] }),
  ];

  const models = () => [
    catalogueModel(),
    catalogueModel({ id: "cm_gpt", provider: "openai", model_id: "gpt-5", effective: { ...catalogueModel().effective, display_name: "GPT-5" } }),
  ];
  const cell = (text: RegExp) => {
    const found = screen.getAllByRole("gridcell").find((c) => text.test(c.textContent ?? ""));
    if (!found) throw new Error(`no row reads ${text}`);
    return found;
  };

  it("shows what each limit counts as chips with marks, folding the rest into a count", async () => {
    signedIn();
    stubProject({ limits: scoped() });
    await renderApp(projectPath("limits"));

    await screen.findAllByText("Anthropic");
    const anthropic = cell(/^Spend budgetHardAnthropic/);
    expect(anthropic).toHaveTextContent("Per month");
    const mixed = cell(/^Token budget/);
    expect(mixed).toHaveTextContent(/^Token budgetHardDeepSeekGoogle AI Studio\+2Per monthDeepSeek\+3/);
    expect(
      within(mixed).getByLabelText("3 more: Google AI Studio, OpenAI, Claude Sonnet 4.5").parentElement?.parentElement,
      "on a phone, one chip and the rest counted on the second line",
    ).toHaveClass("sm:hidden");
    expect(within(mixed).getByLabelText("2 more: OpenAI, Claude Sonnet 4.5")).toHaveAccessibleDescription("OpenAI and Claude Sonnet 4.5");
    expect(cell(/^Request rate/)).toHaveTextContent("Per minute · All models");
    expect(within(anthropic).getByText("Hard").closest("[aria-description]")).toHaveAttribute("aria-description", "Refuses requests once it is used up.");
  });

  it("narrows the list to the limits that count a provider, kept in the address, and says when none do", async () => {
    signedIn();
    stubProject({ limits: scoped(), models: models() });
    const { user, router } = await renderApp(projectPath("limits"));

    const picker = await screen.findByRole("button", { description: "Provider" });
    expect(picker).toHaveTextContent("All providers");
    const filters = screen.getByRole("toolbar", { name: "Filter limits" });
    expect(filters, "the filters sit in a toolbar under the header, as on every other list").toContainElement(picker);
    expect(within(filters).getByRole("combobox", { name: "Sort" })).toBeInTheDocument();
    expect(within(filters).queryByRole("button", { name: "Add limit" })).not.toBeInTheDocument();
    await user.click(picker);
    await user.click(await screen.findByRole("option", { name: /^Anthropic/ }));
    await waitFor(() => expect(router.state.location.search).toEqual({ provider: "anthropic" }));
    const shown = () => screen.getAllByRole("gridcell").map((c) => c.textContent ?? "");
    await waitFor(() => expect(shown()).toHaveLength(3));
    expect(shown()[1]).toMatch(/^Spend budgetHardAnthropic/);
    expect(shown()[2], "a limit on an Anthropic model counts Anthropic too").toMatch(/^Token budget/);
    expect(requests("GET", LIMITS).map((r) => r.query.get("provider"))).toContain("anthropic");
    await user.click(screen.getByRole("button", { description: "Provider" }));
    await user.click(await screen.findByRole("option", { name: "All providers" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    await waitFor(() => expect(shown()).toHaveLength(4));
  });

  it("asks the gateway which limits count a provider, so a viewer without the catalogue sees model limits too", async () => {
    signedIn();
    stubProject({ limits: scoped(), models: models() });
    on("GET", "orgs/:org/projects/:project/models", apiError(403, "forbidden", "You can't see this project's models."));
    await renderApp(projectPath("limits?provider=anthropic"));

    await waitFor(() => expect(screen.getAllByRole("gridcell")).toHaveLength(3));
    expect(screen.getAllByRole("gridcell")[2], "the gateway knows the model's provider").toHaveTextContent(/^Token budget/);
  });

  it("offers the providers the organization has keys for, so a viewer without the catalogue can pick one a limit names only by model", async () => {
    signedIn({ projectRights: without("models.view") });
    stubProject({ limits: scoped().filter((l) => l.id === "lim_mixed"), models: models() });
    on("GET", "orgs/:org/credentials", { data: [credential({ id: "cred_claude", name: "Claude", provider: "anthropic" })] });
    const { user, router } = await renderApp(projectPath("limits"));

    await user.click(await screen.findByRole("button", { description: "Provider" }));
    await user.click(await screen.findByRole("option", { name: /^Anthropic/ }));
    await waitFor(() => expect(router.state.location.search).toEqual({ provider: "anthropic" }));
    await waitFor(() => expect(screen.getAllByRole("gridcell")).toHaveLength(2));
    expect(screen.getAllByRole("gridcell")[1], "Claude Sonnet 4.5 is Anthropic's").toHaveTextContent(/^Token budget/);
    expect(requests("GET", "orgs/:org/projects/:project/models")).toHaveLength(0);
  });

  it("says the limits couldn't load when the ones counting a provider fail, and loads them again", async () => {
    signedIn();
    stubProject({ limits: scoped(), models: models() });
    on("GET", "orgs/:org/projects/:project/limits", ({ query }: { query: URLSearchParams }) =>
      query.get("provider") ? apiError(503, "unavailable", "Kaeso can't reach its database right now; try again shortly.") : page(scoped()),
    );
    const { user } = await renderApp(projectPath("limits?provider=anthropic"));

    const failed = await screen.findByRole("heading", { name: "The limits couldn't load" });
    const alert = failed.closest("[role=alert]") as HTMLElement;
    expect(alert).toHaveTextContent("Kaeso can't reach its database right now; try again shortly.");
    stubProject({ limits: scoped(), models: models() });
    await user.click(within(alert).getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(screen.getAllByRole("gridcell")).toHaveLength(3));
    expect(screen.getAllByRole("gridcell")[2], "only the limits that count Anthropic").toHaveTextContent(/^Token budget/);
    expect(screen.queryByRole("heading", { name: "The limits couldn't load" })).not.toBeInTheDocument();
  });

  it("says when no limit counts the provider in the address, and clears the filter", async () => {
    signedIn();
    stubProject({ limits: scoped() });
    const { user, router } = await renderApp(projectPath("limits?provider=mistral"));

    expect(await screen.findByText("No limits count Mistral")).toBeInTheDocument();
    expect(screen.getByRole("button", { description: "Provider" }), "the picker names the provider the list shows").toHaveTextContent("Mistral");
    expect(screen.getByText("A limit counts a provider when it names the provider or one of its models.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Clear filters" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    expect(await screen.findAllByRole("gridcell")).toHaveLength(4);
  });

  it("changes what a limit counts from its edit dialog", async () => {
    signedIn();
    stubProject({ limits: scoped(), models: models() });
    on("PATCH", ONE_LIMIT, ({ body }: { body: Record<string, unknown> }) => limit(body as never));
    const { user } = await renderApp(projectPath("limits"));

    await screen.findAllByText("Anthropic");
    await user.click(cell(/^Spend budgetHardAnthropic/));
    const dialog = await screen.findByRole("dialog", { name: "Edit limit" });
    expect(within(dialog).getByText("Up to $200.00 a month for requests to Anthropic.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /^OpenAI/ }));
    await user.keyboard("{Escape}");
    expect(within(dialog).getByText("Up to $200.00 a month for requests to Anthropic and OpenAI.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Remove Anthropic" }));
    expect(within(dialog).getByText("Up to $200.00 a month for requests to OpenAI.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Save limit" }));
    await waitFor(() =>
      expect(requests("PATCH", ONE_LIMIT).map((r) => [r.params.limit, r.body])).toEqual([
        ["lim_anthropic", { amount: "200", alert_thresholds: [80], models: [], providers: ["openai"], hard: true }],
      ]),
    );
  });

  it("reads a scope's model by its provider once several providers are named", async () => {
    signedIn();
    stubProject({ limits: [], models: models() });
    const { user } = await renderApp(projectPath("limits?add=true"));
    const dialog = await screen.findByRole("dialog", { name: /Add limit/ });
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /Claude Sonnet 4.5/ }));
    await user.click(await screen.findByRole("option", { name: /^OpenAI/ }));
    await user.keyboard("{Escape}");
    expect(within(dialog).getByText("Counts requests to OpenAI and Claude Sonnet 4.5 at Anthropic.")).toBeInTheDocument();
  });
});

describe("windows and what a limit counts", () => {
  const twoProviders = () => [
    catalogueModel(),
    catalogueModel({ id: "cm_gpt", provider: "openai", model_id: "gpt-5", effective: { ...catalogueModel().effective, display_name: "GPT-5" } }),
  ];

  const addDialog = () => screen.findByRole("dialog", { name: "Add limit" });

  it("adds a rolling output token budget and shows what it would have used", async () => {
    signedIn();
    stubProject({ limits: [], models: twoProviders() });
    on("POST", `${LIMITS}/preview`, ({ body }: { body: Record<string, unknown> }) => ({
      used: "1200",
      amount: String(body.amount),
      currency: null,
      window_start: "2026-10-14T06:00:00Z",
      resets_at: null,
      description: "output token budget of 5,000 tokens over 6 hours",
    }));
    on("POST", LIMITS, ({ body }: { body: Record<string, unknown> }) =>
      limit({ ...(body as Partial<LimitView>), id: "lim_new", description: "output token budget of 5,000 tokens over 6 hours" }),
    );
    const { user } = await renderApp(projectPath("limits?add=true"));
    const dialog = await addDialog();
    await user.click(within(dialog).getByRole("combobox", { name: "What it limits" }));
    await user.click(await screen.findByRole("option", { name: /Token budget/ }));
    await user.click(within(dialog).getByRole("combobox", { name: "Period" }));
    await user.click(await screen.findByRole("option", { name: /^Hour/ }));
    await user.click(within(dialog).getByRole("button", { name: /^More options/ }));
    await user.click(within(dialog).getByRole("radio", { name: "Rolling" }));
    const hours = within(dialog).getByRole("spinbutton", { name: "Last hours" });
    expect(within(dialog).getByText("The last 24 hours, freeing up hour by hour.")).toBeInTheDocument();
    await user.clear(hours);
    await user.type(hours, "6");
    expect(within(dialog).getByText("The last 6 hours, freeing up hour by hour.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Counts" }));
    await user.click(await screen.findByRole("option", { name: "Output tokens" }));
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "5000");
    expect(await within(dialog).findByText("Used so far in this period: 1,200 output tokens, 24% of this amount.")).toBeInTheDocument();
    expect(requests("POST", `${LIMITS}/preview`).at(-1)?.body).toMatchObject({ level: "project", period: "hour", rolling: 6, measure: "output" });
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));
    await waitFor(() =>
      expect(requests("POST", LIMITS).map((r) => r.body)).toEqual([
        {
          level: "project",
          kind: "token_budget",
          amount: "5000",
          period: "hour",
          hard: true,
          alert_thresholds: [50, 80, 100],
          rolling: 6,
          measure: "output",
        },
      ]),
    );
  });

  it.each([
    ["a read-only demo", apiError(403, "permission_denied", "This demo is read-only; install Kaeso to change it.")],
    ["a missing right", apiError(403, "permission_denied", "Forbidden.", { right: "limits.manage" })],
    ["a gateway that fails", apiError(500, "internal", "Something went wrong; try again.")],
  ])("leaves the hint out and raises no notice when a preview fails: %s", async (_why, refusal) => {
    signedIn();
    stubProject({ limits: [], models: twoProviders() });
    let refused = false;
    on("POST", `${LIMITS}/preview`, () =>
      refused ? refusal : { used: "50", amount: "200", currency: "USD", window_start: null, resets_at: null, description: "" },
    );
    const { user } = await renderApp(projectPath("limits?add=true"));
    const dialog = await addDialog();
    const amount = within(dialog).getByRole("spinbutton", { name: "Amount" });
    await user.type(amount, "200");
    expect(await within(dialog).findByText(/^Used so far/)).toBeInTheDocument();
    refused = true;
    await user.type(amount, "0");
    await waitFor(() => expect(within(dialog).queryByText(/^Used so far/)).not.toBeInTheDocument());
    expect(requests("POST", `${LIMITS}/preview`).at(-1)?.body).toMatchObject({ amount: "2000" });
    expect(screen.getByRole("region", { name: "Notifications" })).toHaveTextContent(/^$/);
    expect(within(dialog).getByRole("button", { name: "Add limit" })).toBeEnabled();
  });

  it("adds a weekly budget from Friday 09:00 for one provider and another for the next", async () => {
    signedIn();
    stubProject({ limits: [], models: twoProviders() });
    on("POST", `${LIMITS}/preview`, () => ({ used: "0", amount: "200", currency: "USD", window_start: null, resets_at: null, description: "" }));
    on("POST", LIMITS, ({ body }: { body: Record<string, unknown> }) =>
      limit({ ...(body as Partial<LimitView>), id: `lim_${String((body.providers as string[])[0])}` }),
    );
    const { user } = await renderApp(projectPath("limits?add=true"));
    const dialog = await addDialog();
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /^Anthropic/ }));
    await user.keyboard("{Escape}");
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "200");
    await user.click(within(dialog).getByRole("combobox", { name: "Period" }));
    await user.click(await screen.findByRole("option", { name: /^Week/ }));
    await user.click(within(dialog).getByRole("button", { name: /^More options/ }));
    expect(within(dialog).queryByRole("radio", { name: "Rolling" }), "weeks don't roll").not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Starts at" }));
    await user.click(await screen.findByRole("option", { name: "09:00" }));
    await user.click(within(dialog).getByRole("combobox", { name: "Week starts on" }));
    await user.click(await screen.findByRole("option", { name: "Friday" }));
    expect(await within(dialog).findByText("Nothing used so far in this period.")).toBeInTheDocument();

    await user.click(within(dialog).getByRole("button", { name: "Add another provider" }));
    expect(within(dialog).getByRole("combobox", { name: "Provider" })).toHaveTextContent("OpenAI");
    expect(within(dialog).queryByRole("button", { name: "Add another provider" }), "no provider is left").not.toBeInTheDocument();
    await hoverReason(user, within(dialog).getByRole("button", { name: "Add limit" }), "Enter an amount above zero.");
    const amounts = within(dialog).getAllByRole("spinbutton", { name: "Amount" });
    await user.type(amounts[1] as HTMLElement, "100");
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));
    expect(await notifications().findByText("Added 2 limits")).toBeInTheDocument();
    const window = { period: "week", reset_hour: 9, week_starts_on: "friday" };
    expect(requests("POST", LIMITS).map((r) => r.body)).toEqual([
      expect.objectContaining({ amount: "200", providers: ["anthropic"], ...window }),
      expect.objectContaining({ amount: "100", providers: ["openai"], ...window }),
    ]);
  });

  it("rolls a daily budget over days and starts a monthly one on a chosen day, in the organization's zone", async () => {
    signedIn();
    stubProject({ limits: [], models: twoProviders() });
    on("GET", "orgs/:org", () => org({ limits_time_zone: "Asia/Tokyo" }));
    on("POST", `${LIMITS}/preview`, () => ({ used: "0", amount: "30", currency: "USD", window_start: null, resets_at: null, description: "" }));
    on("POST", LIMITS, ({ body }: { body: Record<string, unknown> }) => limit({ ...(body as Partial<LimitView>), id: "lim_new" }));
    const { user } = await renderApp(projectPath("limits?add=true"));
    const dialog = await addDialog();
    await user.click(within(dialog).getByRole("combobox", { name: "Period" }));
    await user.click(await screen.findByRole("option", { name: /^Day/ }));
    await user.click(within(dialog).getByRole("button", { name: /^More options/ }));
    await user.click(within(dialog).getByRole("radio", { name: "Rolling" }));
    expect(within(dialog).getByRole("spinbutton", { name: "Last days" })).toBeInTheDocument();
    expect(within(dialog).getByText("The last 7 days, freeing up hour by hour.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("radio", { name: "Calendar" }));
    expect(within(dialog).queryByRole("spinbutton", { name: "Last days" })).not.toBeInTheDocument();
    expect(await within(dialog).findByText("In Asia/Tokyo.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Period" }));
    await user.click(await screen.findByRole("option", { name: /^Month/ }));
    const day = within(dialog).getByRole("spinbutton", { name: "Starts on day" });
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "30");
    await user.clear(day);
    await user.type(day, "31");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Add limit" }), "The month's reset day is 1 to 28.");
    await user.clear(day);
    await user.type(day, "15");
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));
    await waitFor(() => expect(requests("POST", LIMITS).at(-1)?.body).toMatchObject({ period: "month", reset_day: 15 }));
  });

  it("moves an extra limit to another provider, and leaves the extras out of a tool call rate", async () => {
    signedIn();
    stubProject({
      limits: [],
      models: [
        ...twoProviders(),
        catalogueModel({
          id: "cm_ds",
          provider: "deepseek",
          model_id: "deepseek-flash",
          effective: { ...catalogueModel().effective, display_name: "DeepSeek Flash" },
        }),
      ],
    });
    on("POST", `${LIMITS}/preview`, () => ({ used: "0", amount: "1000", currency: null, window_start: null, resets_at: null, description: "" }));
    on("POST", LIMITS, ({ body }: { body: Record<string, unknown> }) => limit({ ...(body as Partial<LimitView>), id: "lim_new" }));
    const { user } = await renderApp(projectPath("limits?add=true"));
    const dialog = await addDialog();
    await user.click(within(dialog).getByRole("combobox", { name: "What it limits" }));
    await user.click(await screen.findByRole("option", { name: /Token budget/ }));
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /^Anthropic/ }));
    await user.keyboard("{Escape}");
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "1000");
    await user.click(within(dialog).getByRole("button", { name: "Add another provider" }));
    const provider = within(dialog).getByRole("combobox", { name: "Provider" });
    expect(provider).toHaveTextContent("OpenAI");
    await user.click(provider);
    await user.click(await screen.findByRole("option", { name: "DeepSeek" }));
    await user.click(within(dialog).getByRole("button", { name: "Add another provider" }));
    expect(within(dialog).getAllByRole("combobox", { name: "Provider" })[1]).toHaveTextContent("OpenAI");
    await user.type(within(dialog).getAllByRole("spinbutton", { name: "Amount" })[1] as HTMLElement, "500");
    await user.type(within(dialog).getAllByRole("spinbutton", { name: "Amount" })[2] as HTMLElement, "700");
    expect(within(dialog).getAllByText("tokens").length).toBeGreaterThan(1);
    await user.click(within(dialog).getByRole("combobox", { name: "What it limits" }));
    await user.click(await screen.findByRole("option", { name: /Tool call rate/ }));
    expect(within(dialog).queryByRole("button", { name: "Add another provider" })).not.toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));
    await waitFor(() => expect(requests("POST", LIMITS)).toHaveLength(1));
    expect(requests("POST", LIMITS)[0]?.body).toMatchObject({ kind: "tool_call_rate", amount: "1000" });
  });

  it("keeps only the limits not added yet when one is refused, so trying again adds none twice", async () => {
    signedIn();
    stubProject({
      limits: [],
      models: [
        ...twoProviders(),
        catalogueModel({
          id: "cm_ds",
          provider: "deepseek",
          model_id: "deepseek-flash",
          effective: { ...catalogueModel().effective, display_name: "DeepSeek Flash" },
        }),
      ],
    });
    on("POST", `${LIMITS}/preview`, () => ({ used: "0", amount: "200", currency: "USD", window_start: null, resets_at: null, description: "" }));
    on("POST", LIMITS, ({ body }: { body: Record<string, unknown> }) => {
      const provider = (body.providers as string[] | undefined)?.[0];
      if (provider === "openai") return apiError(409, "conflict", "This subject already has a limit of this kind, scope and period.");
      return limit({ ...(body as Partial<LimitView>), id: `lim_${String(provider)}`, description: `monthly spend budget for ${String(provider)}` });
    });
    const { user } = await renderApp(projectPath("limits?add=true"));
    const dialog = await addDialog();
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /^Anthropic/ }));
    await user.keyboard("{Escape}");
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "200");
    await user.click(within(dialog).getByRole("button", { name: "Add another provider" }));
    await user.type(within(dialog).getAllByRole("spinbutton", { name: "Amount" })[1] as HTMLElement, "100");
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));
    expect(await notifications().findByText("Added 1 limit; the others are still here")).toBeInTheDocument();
    expect(await within(dialog).findByText("Up to $100.00 a month for requests to OpenAI.")).toBeInTheDocument();
    expect(within(dialog).queryByRole("combobox", { name: "Provider" })).not.toBeInTheDocument();
    // OpenAI keeps refusing, so the one left moves to DeepSeek before it is added.
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /^OpenAI/ }));
    await user.click(await screen.findByRole("option", { name: /^DeepSeek(?! Flash)/ }));
    await user.keyboard("{Escape}");
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));
    expect(await notifications().findByText("Added the monthly spend budget of 100 USD")).toBeInTheDocument();
    expect(requests("POST", LIMITS).map((r) => (r.body as { providers: string[] }).providers)).toEqual([["anthropic"], ["openai"], ["deepseek"]]);
  });

  it("offers a copy to a key whose budget counts other tokens", async () => {
    signedIn();
    stubProject({
      keys: [apiKey(), apiKey({ id: "key_taken", name: "taken-key" })],
      limits: [
        limit({
          id: "lim_out",
          level: "key",
          kind: "token_budget",
          measure: "output",
          amount: "1000",
          currency: null,
          subject: { type: "key", id: "key_web" },
          description: "monthly output token budget of 1,000 tokens",
        }),
        limit({
          id: "lim_in",
          level: "key",
          kind: "token_budget",
          measure: "input",
          amount: "1000",
          currency: null,
          subject: { type: "key", id: "key_taken" },
          description: "monthly input token budget of 1,000 tokens",
        }),
      ],
    });
    const { user } = await renderApp(projectPath("limits"));
    await user.click(await screen.findByRole("button", { name: "Actions for the monthly output token budget of 1,000 tokens" }));
    await user.click(await screen.findByRole("menuitem", { name: "Copy to…" }));
    const dialog = await screen.findByRole("dialog", { name: /Copy limit/ });
    await user.click(within(dialog).getByRole("combobox", { name: "Key" }));
    expect(await screen.findByRole("option", { name: /taken-key/ })).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: /checkout-web/ })).not.toBeInTheDocument();
  });

  it("names rolling windows and request budgets in the list", async () => {
    signedIn();
    stubProject({
      limits: [
        limit({
          id: "lim_roll",
          kind: "token_budget",
          period: "day",
          rolling: 7,
          measure: "output",
          amount: "1000",
          currency: null,
          description: "output token budget of 1,000 tokens over 7 days",
        }),
        limit({
          id: "lim_req",
          kind: "request_budget",
          period: "week",
          amount: "500",
          currency: null,
          used: "20",
          description: "weekly request budget of 500 requests",
        }),
      ],
    });
    await renderApp(projectPath("limits"));
    await waitFor(() => expect(cells().join("|")).toContain("Last 7 days"));
    expect(cells().join("|")).toContain("Frees up hour by hour");
    expect(cells().join("|")).toContain("Per week");
    expect(cells().join("|")).toContain("Output token budget");
    expect(cells().join("|")).toContain("Request budget");
  });
});
