import { describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import { ORG, OTHER_PROJECT, PROJECT, membership, project, signedIn, whoAmI } from "~/test/fixtures";
import { hoverReason, notifications, paged } from "~/test/fixtures/org";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import type { OrgLimitModel, OrgLimitView } from "~/api/generated/types";
import { asPhone } from "~/test/phone";

const PATH = `/settings/orgs/${ORG}/limits`;
const LIST = "orgs/:org/limits";
const ONE = "orgs/:org/limits/:limit";
const MODELS = "orgs/:org/limits/models";

function orgLimit(over: Partial<OrgLimitView> = {}): OrgLimitView {
  return {
    id: "lim_org",
    group: null,
    each_member: false,
    kind: "spend_budget",
    models: [],
    providers: ["anthropic"],
    projects: [],
    period: "month",
    rolling: null,
    reset_hour: 0,
    week_starts_on: "monday",
    reset_day: 1,
    measure: "all",
    window_start: "2026-10-01T00:00:00Z",
    amount: "200",
    currency: "USD",
    hard: true,
    alert_thresholds: [50, 80, 100],
    used: "50",
    observed: null,
    resets_at: "2026-11-01T00:00:00Z",
    description: "monthly spend budget of 200 USD",
    created_at: "2026-10-01T10:00:00Z",
    updated_at: "2026-10-01T10:00:00Z",
    revision: 2,
    ...over,
  };
}

const offered: OrgLimitModel[] = [
  { model: "anthropic/claude-opus-5-5", provider: "anthropic", model_id: "claude-opus-5-5", name: "Claude Opus 5.5", deprecated: false },
  { model: "openai/gpt-5.4", provider: "openai", model_id: "gpt-5.4", name: "GPT-5.4", deprecated: false },
];

function stub(limits: OrgLimitView[]) {
  on("GET", LIST, paged(limits));
  on("GET", MODELS, paged(offered));
}

function group(id: string, name: string) {
  return { id, name, external_id: null, source: "manual", members: 2, synced_at: null, created_at: "2026-10-01T10:00:00Z", updated_at: "2026-10-01T10:00:00Z" };
}

const cell = async (text: RegExp) => {
  const grid = await screen.findByRole("grid", { name: "Limits" });
  return within(grid).findByRole("gridcell", { name: text });
};

describe("the organization's limits", () => {
  it("lists each limit with what it counts, its projects and its use", async () => {
    signedIn();
    stub([
      orgLimit(),
      orgLimit({
        id: "lim_opus",
        kind: "token_budget",
        providers: [],
        models: ["anthropic/claude-opus-5-5"],
        projects: [OTHER_PROJECT],
        amount: "1000000",
        used: null,
        currency: null,
        hard: false,
        description: "monthly token budget of 1000000 tokens",
      }),
    ]);
    await renderApp(PATH);
    expect(await screen.findByRole("heading", { name: "Limits", level: 1 })).toBeInTheDocument();
    const anthropic = await cell(/^Spend budget/);
    expect(anthropic).toHaveTextContent(/^Spend budgetHardAnthropic/);
    expect(anthropic).toHaveTextContent("Per month · All projects");
    expect(anthropic).toHaveTextContent("$50.00 of $200.00");
    const opus = await cell(/^Token budget/);
    expect(opus).toHaveTextContent(/^Token budgetSoftClaude Opus 5.5/);
    expect(opus).toHaveTextContent("Per month · Support triage");
  });

  it("on a phone, gives a limit's meter the whole row under its name, as on a project's page", async () => {
    asPhone();
    signedIn();
    stub([orgLimit()]);
    await renderApp(PATH);
    const row = await cell(/Spend budget/);
    const amount = within(row).getByText(/^\$50\.00 of \$200\.00$/);
    // In the row's end the meter would have half the width at most.
    expect(amount.closest(".items-end")).toBeNull();
    expect(amount.closest(".flex-wrap")).not.toBeNull();
  });

  it("lists a session's limit by its amount per session, without a meter of use", async () => {
    signedIn();
    stub([
      orgLimit({
        id: "lim_session",
        providers: [],
        period: "session",
        amount: "5",
        used: null,
        window_start: null,
        resets_at: null,
        description: "spend budget of 5 USD per session",
      }),
    ]);
    await renderApp(PATH);
    const session = await cell(/^Spend budget/);
    expect(session).toHaveTextContent("Per session · All projects");
    expect(session).toHaveTextContent("$5.00 per session");
    expect(session).toHaveTextContent("Each session on its own");
    expect(screen.queryAllByRole("meter")).toEqual([]);
  });

  it("adds a limit on chosen projects, naming models by provider and id", async () => {
    signedIn();
    stub([]);
    on("POST", LIST, ({ body }: { body: Record<string, unknown> }) => orgLimit({ ...(body as Partial<OrgLimitView>), id: "lim_new" }));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("No organization limits yet")).toBeInTheDocument();
    await user.click(screen.getAllByRole("button", { name: "Add limit" })[0] as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: "Add limit" });
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /Claude Opus 5.5/ }));
    await user.keyboard("{Escape}");
    expect(within(dialog).getByText("Counts requests to Claude Opus 5.5.")).toBeInTheDocument();
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "200");
    expect(within(dialog).getByText("Every project, also those added later.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Counts requests in" }));
    await user.click(await screen.findByRole("option", { name: "Support triage" }));
    await user.keyboard("{Escape}");
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));
    await waitFor(() =>
      expect(requests("POST", LIST).map((r) => r.body)).toEqual([
        {
          kind: "spend_budget",
          amount: "200",
          period: "month",
          models: ["anthropic/claude-opus-5-5"],
          hard: true,
          alert_thresholds: [50, 80, 100],
          projects: [OTHER_PROJECT],
        },
      ]),
    );
    expect(await notifications().findByText("Added the monthly spend budget of 200 USD")).toBeInTheDocument();
  });

  it("adds a limit for each member of a group, and names the group in its row", async () => {
    signedIn();
    stub([orgLimit({ id: "lim_team", group: "grp_contractors", each_member: false, description: "monthly spend budget of 200 USD" })]);
    on("GET", "orgs/:org/groups", paged([group("grp_contractors", "Contractors")]));
    on("POST", LIST, ({ body }: { body: Record<string, unknown> }) =>
      orgLimit({ ...(body as Partial<OrgLimitView>), id: "lim_each", description: "monthly spend budget of 10 USD per member" }),
    );
    const { user } = await renderApp(PATH);
    expect(await cell(/^Spend budget/)).toHaveTextContent("Per month · Group Contractors · All projects");
    await user.click(screen.getAllByRole("button", { name: "Add limit" })[0] as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: "Add limit" });
    await user.click(within(dialog).getByRole("combobox", { name: "Applies to" }));
    await user.click(await screen.findByRole("option", { name: "A group" }));
    expect(within(dialog).getByRole("combobox", { name: "Group" })).toHaveTextContent("Contractors");
    expect(within(dialog).getByText("The group's members count together against the amount.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("switch", { name: "Each member on their own" }));
    expect(within(dialog).getByText("Each member of the group has the amount for themselves.")).toBeInTheDocument();
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "10");
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));
    await waitFor(() =>
      expect(requests("POST", LIST).map((r) => r.body)).toEqual([expect.objectContaining({ group: "grp_contractors", each_member: true, amount: "10" })]),
    );
    expect(await notifications().findByText("Added the monthly spend budget of 10 USD per member")).toBeInTheDocument();
  });

  it("names a group's limit by its id when the groups can't be read, and goes back to the organization", async () => {
    signedIn();
    stub([orgLimit({ id: "lim_each", group: "grp_gone", each_member: true })]);
    on("GET", "orgs/:org/groups", paged([group("grp_contractors", "Contractors")]));
    const { user } = await renderApp(PATH);
    expect(await cell(/^Spend budget/)).toHaveTextContent("Per month · Each member of grp_gone · All projects");
    await user.click(screen.getAllByRole("button", { name: "Add limit" })[0] as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: "Add limit" });
    await user.click(within(dialog).getByRole("combobox", { name: "Applies to" }));
    await user.click(await screen.findByRole("option", { name: "A group" }));
    await user.click(within(dialog).getByRole("combobox", { name: "Applies to" }));
    await user.click(await screen.findByRole("option", { name: "The organization" }));
    expect(within(dialog).queryByRole("combobox", { name: "Group" })).not.toBeInTheDocument();
  });

  it("refuses a second limit with the same kind, period, scope and projects before sending it", async () => {
    signedIn();
    stub([orgLimit({ projects: [OTHER_PROJECT] })]);
    const { user } = await renderApp(PATH);
    await cell(/^Spend budget/);
    await user.click(screen.getAllByRole("button", { name: "Add limit" })[0] as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: "Add limit" });
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /^Anthropic/ }));
    await user.keyboard("{Escape}");
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "50");
    expect(within(dialog).getByRole("button", { name: "Add limit" }), "every project isn't Support triage alone").not.toHaveAttribute("aria-disabled");
    await user.click(within(dialog).getByRole("combobox", { name: "Counts requests in" }));
    await user.click(await screen.findByRole("option", { name: "Support triage" }));
    await user.keyboard("{Escape}");
    await hoverReason(
      user,
      within(dialog).getByRole("button", { name: "Add limit" }),
      "The organization already has this limit for these providers, models and projects",
    );
  });

  it("refuses a group's second limit of the same kind, and takes one for each member beside the pooled one", async () => {
    signedIn();
    stub([orgLimit({ group: "grp_contractors" })]);
    on("GET", "orgs/:org/groups", paged([group("grp_contractors", "Contractors")]));
    const { user } = await renderApp(PATH);
    await cell(/^Spend budget/);
    await user.click(screen.getAllByRole("button", { name: "Add limit" })[0] as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: "Add limit" });
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /^Anthropic/ }));
    await user.keyboard("{Escape}");
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "50");
    expect(within(dialog).getByRole("button", { name: "Add limit" }), "the organization's own isn't the group's").not.toHaveAttribute("aria-disabled");
    await user.click(within(dialog).getByRole("combobox", { name: "Applies to" }));
    await user.click(await screen.findByRole("option", { name: "A group" }));
    await hoverReason(
      user,
      within(dialog).getByRole("button", { name: "Add limit" }),
      "The organization already has this limit for these providers, models and projects",
    );
    await user.click(within(dialog).getByRole("switch", { name: "Each member on their own" }));
    expect(within(dialog).getByRole("button", { name: "Add limit" })).not.toHaveAttribute("aria-disabled");
  });

  it("edits a group's limit by the group's id for someone who can't see the groups", async () => {
    const rights = membership().rights.filter((r) => r !== "members.view");
    signedIn({ session: whoAmI({ memberships: [membership({ rights })] }) });
    stub([orgLimit({ group: "grp_contractors" })]);
    const { user } = await renderApp(PATH);
    await cell(/^Spend budget/);
    await user.click(screen.getByRole("button", { name: "Actions for the monthly spend budget of 200 USD" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit limit" });
    expect(within(dialog).getByRole("combobox", { name: "Group" })).toHaveTextContent("grp_contractors");
    expect(within(dialog).getByRole("combobox", { name: "Group" })).toBeDisabled();
    expect(requests("GET", "orgs/:org/groups")).toHaveLength(0);
  });

  it("changes a limit's projects and removes one", async () => {
    signedIn();
    stub([orgLimit()]);
    on("PATCH", ONE, ({ body }: { body: Record<string, unknown> }) => orgLimit({ ...(body as Partial<OrgLimitView>), revision: 3 }));
    on("DELETE", ONE, () => new Response(null, { status: 204 }));
    const { user } = await renderApp(PATH);
    await cell(/^Spend budget/);
    await user.click(screen.getByRole("button", { name: "Actions for the monthly spend budget of 200 USD" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit limit" });
    await user.click(within(dialog).getByRole("combobox", { name: "Counts requests in" }));
    await user.click(await screen.findByRole("option", { name: "Checkout assistant" }));
    await user.keyboard("{Escape}");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(requests("PATCH", ONE)).toHaveLength(1));
    const [patch] = requests("PATCH", ONE);
    expect(patch?.body).toEqual({
      amount: "200",
      hard: true,
      alert_thresholds: [50, 80, 100],
      projects: [PROJECT],
      models: [],
      providers: ["anthropic"],
    });
    expect(patch?.headers.get("if-match")).toBe('"2"');

    await user.click(screen.getByRole("button", { name: "Actions for the monthly spend budget of 200 USD" }));
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    await user.click(await screen.findByRole("button", { name: "Remove limit" }));
    expect(await notifications().findByText("Removed the monthly spend budget of 200 USD")).toBeInTheDocument();
    expect(requests("DELETE", ONE)).toHaveLength(1);
  });

  it("shows a minute rate's last minute, use that sources reported, and a project it no longer finds by its id", async () => {
    signedIn();
    stub([
      orgLimit({
        id: "lim_rate",
        kind: "request_rate",
        period: "minute",
        amount: "0",
        used: "0",
        currency: null,
        providers: ["deepseek"],
        resets_at: null,
        description: "request rate of 0 requests per minute",
      }),
      orgLimit({ id: "lim_seen", observed: "3", projects: ["proj_gone"], description: "monthly spend budget of 200 USD" }),
    ]);
    await renderApp(PATH);
    const rate = await cell(/^Request rate/);
    expect(rate).toHaveTextContent("Per minute · All projects");
    expect(rate).toHaveTextContent("Last minute");
    const seen = await cell(/^Spend budget/);
    expect(seen).toHaveTextContent("Per month · proj_gone · $3.00 reported by sources");
  });

  it("adds a request rate from the keyboard, offering only projects that aren't archived", async () => {
    signedIn();
    stub([]);
    on(
      "GET",
      "orgs/:org/projects",
      paged([
        project(),
        project({ id: OTHER_PROJECT, name: "Support triage" }),
        project({ id: "proj_old", name: "Old pilot", archived_at: "2026-09-01T00:00:00Z" }),
      ]),
    );
    on("POST", LIST, ({ body }: { body: Record<string, unknown> }) =>
      orgLimit({ ...(body as Partial<OrgLimitView>), id: "lim_new", description: "request rate of 5 requests per minute" }),
    );
    const { user } = await renderApp(PATH);
    await screen.findByText("No organization limits yet");
    await user.keyboard("c");
    const dialog = await screen.findByRole("dialog", { name: "Add limit" });
    await user.click(within(dialog).getByRole("combobox", { name: "What it limits" }));
    await user.click(await screen.findByRole("option", { name: /Request rate/ }));
    await user.click(within(dialog).getByRole("combobox", { name: "Counts requests in" }));
    expect((await screen.findAllByRole("option")).map((o) => o.textContent)).toEqual(["Checkout assistant", "Support triage"]);
    await user.keyboard("{Escape}");
    const amount = within(dialog).getByRole("spinbutton", { name: "Amount" });
    await user.type(amount, "{Enter}");
    expect(requests("POST", LIST)).toHaveLength(0);
    await user.type(amount, "5{Enter}");
    await waitFor(() =>
      expect(requests("POST", LIST).map((r) => r.body)).toEqual([
        { kind: "request_rate", amount: "5", period: "minute", hard: true, alert_thresholds: [], projects: [] },
      ]),
    );
    expect(await notifications().findByText("Added the request rate of 5 requests per minute")).toBeInTheDocument();
  });

  it("closes the editor on Cancel, and when the limit changed meanwhile", async () => {
    signedIn();
    stub([orgLimit()]);
    on("PATCH", ONE, apiError(412, "precondition_failed", "This limit changed since you opened it; reload and try again."));
    const { user } = await renderApp(PATH);
    await cell(/^Spend budget/);
    const edit = async () => {
      await user.click(screen.getByRole("button", { name: "Actions for the monthly spend budget of 200 USD" }));
      await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
      return screen.findByRole("dialog", { name: "Edit limit" });
    };
    await user.click(within(await edit()).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.click(within(await edit()).getByRole("button", { name: "Save" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(requests("PATCH", ONE)).toHaveLength(1);
  });

  it("keeps the removal open when it is refused, and closes it when the limit changed meanwhile", async () => {
    signedIn();
    stub([orgLimit()]);
    on("DELETE", ONE, apiError(409, "conflict", "The limit is being changed; try again."));
    const { user } = await renderApp(PATH);
    await cell(/^Spend budget/);
    await user.click(screen.getByRole("button", { name: "Actions for the monthly spend budget of 200 USD" }));
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    await user.click(await screen.findByRole("button", { name: "Remove limit" }));
    expect((await notifications().findAllByText("The limit is being changed; try again.")).length).toBeGreaterThan(0);
    expect(screen.getByRole("alertdialog")).toBeInTheDocument();
    on("DELETE", ONE, apiError(412, "precondition_failed", "This limit changed since you opened it; reload and try again."));
    await user.click(screen.getByRole("button", { name: "Remove limit" }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
    expect(requests("DELETE", ONE)).toHaveLength(2);
  });

  it("adds a limit for each of two providers at once, previewing the first", async () => {
    signedIn();
    stub([]);
    on("POST", `${LIST}/preview`, ({ body }: { body: Record<string, unknown> }) => ({
      used: "50",
      amount: String(body.amount),
      currency: "USD",
      window_start: null,
      resets_at: null,
      description: "",
    }));
    on("POST", LIST, ({ body }: { body: Record<string, unknown> }) => orgLimit({ ...(body as Partial<OrgLimitView>), id: `lim_${String(body.amount)}` }));
    const { user } = await renderApp(PATH);
    await screen.findByText("No organization limits yet");
    await user.click(screen.getAllByRole("button", { name: "Add limit" })[0] as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: "Add limit" });
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /^Anthropic/ }));
    await user.keyboard("{Escape}");
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "200");
    expect(await within(dialog).findByText("Used so far in this window: $50.00, 25% of this amount.")).toBeInTheDocument();
    expect(requests("POST", `${LIST}/preview`).at(-1)?.body).toMatchObject({ providers: ["anthropic"], amount: "200", projects: [] });
    await user.click(within(dialog).getByRole("button", { name: "Add another provider" }));
    await user.type(within(dialog).getAllByRole("spinbutton", { name: "Amount" })[1] as HTMLElement, "100");
    await user.click(within(dialog).getByRole("button", { name: "Remove the limit for OpenAI" }));
    await user.click(within(dialog).getByRole("button", { name: "Add another provider" }));
    await user.type(within(dialog).getAllByRole("spinbutton", { name: "Amount" })[1] as HTMLElement, "100");
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));
    expect(await notifications().findByText("Added 2 limits")).toBeInTheDocument();
    expect(requests("POST", LIST).map((r) => [(r.body as { providers?: string[] }).providers, (r.body as { amount: string }).amount])).toEqual([
      [["anthropic"], "200"],
      [["openai"], "100"],
    ]);
  });

  it("keeps the providers not added yet when the organization refuses one", async () => {
    signedIn();
    stub([]);
    on(
      "GET",
      MODELS,
      paged([...offered, { model: "deepseek/deepseek-flash", provider: "deepseek", model_id: "deepseek-flash", name: "DeepSeek Flash", deprecated: false }]),
    );
    on("POST", `${LIST}/preview`, () => ({ used: "0", amount: "200", currency: "USD", window_start: null, resets_at: null, description: "" }));
    on("POST", LIST, ({ body }: { body: Record<string, unknown> }) => {
      const provider = (body.providers as string[] | undefined)?.[0];
      if (provider === "openai") return apiError(409, "conflict", "The organization already has this limit for these providers, models and projects.");
      return orgLimit({ ...(body as Partial<OrgLimitView>), id: `lim_${String(provider)}` });
    });
    const { user } = await renderApp(PATH);
    await screen.findByText("No organization limits yet");
    await user.click(screen.getAllByRole("button", { name: "Add limit" })[0] as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: "Add limit" });
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /^Anthropic/ }));
    await user.keyboard("{Escape}");
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "200");
    await user.click(within(dialog).getByRole("button", { name: "Add another provider" }));
    await user.type(within(dialog).getAllByRole("spinbutton", { name: "Amount" })[1] as HTMLElement, "100");
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));
    expect(await notifications().findByText("Added 1 limit; the others are still here")).toBeInTheDocument();
    expect(await within(dialog).findByText("Up to $100.00 a month for requests to OpenAI.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /^OpenAI/ }));
    await user.click(await screen.findByRole("option", { name: /^DeepSeek(?! Flash)/ }));
    await user.keyboard("{Escape}");
    await user.click(within(dialog).getByRole("button", { name: "Add limit" }));
    await waitFor(() => expect(requests("POST", LIST)).toHaveLength(3));
    expect(requests("POST", LIST).map((r) => (r.body as { providers: string[] }).providers)).toEqual([["anthropic"], ["openai"], ["deepseek"]]);
  });

  it("names a rolling limit's window and how it frees up", async () => {
    signedIn();
    stub([orgLimit({ period: "day", rolling: 7, description: "spend budget of 200 USD over 7 days", resets_at: null })]);
    await renderApp(PATH);
    const row = await cell(/^Spend budget/);
    expect(row).toHaveTextContent("Last 7 days · All projects");
    expect(row).toHaveTextContent("Frees up hour by hour");
  });

  it("says why the limits can't load and loads them again", async () => {
    signedIn();
    on("GET", LIST, apiError(500, "internal", "Something went wrong."));
    on("GET", MODELS, paged(offered));
    const { user } = await renderApp(PATH);
    const failed = await screen.findByRole("heading", { name: "The organization's limits couldn't load" });
    const alert = failed.closest("[role=alert]") as HTMLElement;
    expect(alert).toHaveTextContent("Something went wrong.");
    stub([orgLimit()]);
    await user.click(within(alert).getByRole("button", { name: "Try again" }));
    expect(await screen.findByRole("grid", { name: "Limits" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "The organization's limits couldn't load" })).not.toBeInTheDocument();
  });

  it("shows the API's message when a change is refused", async () => {
    signedIn();
    stub([orgLimit()]);
    on("PATCH", ONE, apiError(409, "conflict", "First lower the limits that allow more than this one: the project in Checkout assistant (500)."));
    const { user } = await renderApp(PATH);
    await cell(/^Spend budget/);
    await user.click(screen.getByRole("button", { name: "Actions for the monthly spend budget of 200 USD" }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit limit" });
    const amount = within(dialog).getByRole("spinbutton", { name: "Amount" });
    await user.clear(amount);
    await user.type(amount, "100");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(
      (await notifications().findAllByText("First lower the limits that allow more than this one: the project in Checkout assistant (500).")).length,
    ).toBeGreaterThan(0);
  });

  it("is hidden without the right to see it, and read-only without the right to change it", async () => {
    const rights = membership().rights.filter((r) => r !== "org.limits.view" && r !== "org.limits.manage");
    signedIn({ session: whoAmI({ memberships: [membership({ rights })] }) });
    stub([orgLimit()]);
    await renderApp(PATH);
    expect(await screen.findByText("You can't see the organization's limits here")).toBeInTheDocument();
    expect(requests("GET", LIST)).toHaveLength(0);
  });

  it("can't be changed without the right to manage it", async () => {
    const rights = membership().rights.filter((r) => r !== "org.limits.manage");
    signedIn({ session: whoAmI({ memberships: [membership({ rights })] }) });
    stub([orgLimit()]);
    await renderApp(PATH);
    await cell(/^Spend budget/);
    expect(screen.queryByRole("button", { name: "Add limit" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Actions for/ })).not.toBeInTheDocument();
  });
});
