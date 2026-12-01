import { describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import { ORG, OTHER_PROJECT, PROJECT, membership, signedIn, whoAmI } from "~/test/fixtures";
import { notifications, paged } from "~/test/fixtures/org";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import type { OrgLimitModel, OrgLimitView } from "~/api/generated/types";

const PATH = `/settings/orgs/${ORG}/limits`;
const LIST = "orgs/:org/limits";
const ONE = "orgs/:org/limits/:limit";
const MODELS = "orgs/:org/limits/models";

function orgLimit(over: Partial<OrgLimitView> = {}): OrgLimitView {
  return {
    id: "lim_org",
    kind: "spend_budget",
    models: [],
    providers: ["anthropic"],
    projects: [],
    period: "month",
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

  it("refuses a second limit with the same kind, period and scope before sending it", async () => {
    signedIn();
    stub([orgLimit()]);
    const { user } = await renderApp(PATH);
    await cell(/^Spend budget/);
    await user.click(screen.getAllByRole("button", { name: "Add limit" })[0] as HTMLElement);
    const dialog = await screen.findByRole("dialog", { name: "Add limit" });
    await user.click(within(dialog).getByRole("button", { name: /^Counts requests to/ }));
    await user.click(await screen.findByRole("option", { name: /^Anthropic/ }));
    await user.keyboard("{Escape}");
    await user.type(within(dialog).getByRole("spinbutton", { name: "Amount" }), "50");
    expect(within(dialog).getByRole("button", { name: "Add limit" })).toHaveAttribute("aria-disabled", "true");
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
    await waitFor(() => expect(requests("DELETE", ONE)).toHaveLength(1));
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
    expect(screen.getAllByRole("button", { name: "Add limit" })[0]).toHaveAttribute("aria-disabled", "true");
  });
});
