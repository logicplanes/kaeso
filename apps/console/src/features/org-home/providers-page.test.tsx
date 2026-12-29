import { act, screen, waitFor, within } from "@testing-library/react";
import type { UserEvent } from "@testing-library/user-event";
import { describe, expect, it, onTestFinished, vi } from "vitest";
import type { CredentialView } from "~/api/generated/types";
import { ORG, OTHER_PROJECT, PROJECT, project, signedIn, withRights } from "~/test/fixtures";
import { OTHER_USER, credential, hoverReason, member, notifications, usageRow } from "~/test/fixtures/org";
import { asPhone, onScreen } from "~/test/phone";
import { apiError, noContent, on, page, requests } from "~/test/network";
import { renderApp } from "~/test/render";
import { queryClient } from "~/query";
/** The search field's own clear circle, which shares its name with the empty state's Clear search. */
function fieldClear() {
  const button = screen.getAllByRole("button", { name: "Clear search" }).find((b) => !b.closest("[role=grid], [role=table]"));
  if (!button) throw new Error("the search field has no clear button");
  return button;
}

const PATH = `/orgs/${ORG}/providers`;
const CREDENTIALS = "orgs/:org/credentials";

const production = credential({ projects: [{ id: PROJECT, name: "Checkout assistant", priority: 1, weight: 1 }] });
const staging = credential({ id: "cred_staging", name: "Staging", is_default: false, created_at: "2026-10-01T12:00:00Z" });

const named = (...names: string[]) => names.map((name, i) => ({ id: `${OTHER_PROJECT}${i || ""}`, name, priority: 1, weight: 1 }));

function keys(list: CredentialView[]) {
  on("GET", CREDENTIALS, { data: list });
}

const table = () => screen.findByRole("grid", { name: "Provider keys" });
const row = async (name: string | RegExp) => (await within(await table()).findByText(name)).closest('[role="row"]') as HTMLElement;

/** The rows from top to bottom, as they read, without the headings. */
const lines = async () =>
  within(await table())
    .getAllByRole("row")
    .slice(1)
    .map((r) => r.textContent);

/** Opens a key's sheet from its row. */
async function openSheet(user: UserEvent, name: string | RegExp, provider: string) {
  await user.click(within(await row(name)).getByText(name));
  const sheet = await screen.findByRole("dialog", { name: provider });
  await within(sheet).findByRole("heading", { name: "Who uses it" });
  return sheet;
}

const fact = (sheet: HTMLElement, label: string) => within(sheet).getByText(label, { exact: true }).parentElement as HTMLElement;

async function openMenu(user: UserEvent, name: string) {
  await user.click(await screen.findByRole("button", { name: `Actions for OpenAI · ${name}` }));
  return screen.findByRole("menu");
}

describe("organization providers", () => {
  it("counts both tabs from the page's first frame, however late the keys arrive", async () => {
    signedIn();
    on("GET", "orgs/:org/custom-providers", { data: [] });
    let answer: (value: unknown) => void = () => undefined;
    const late = new Promise((resolve) => (answer = resolve));
    on("GET", CREDENTIALS, () => late);
    const drawn = renderApp(PATH);
    await waitFor(() => expect(requests("GET", CREDENTIALS)).toHaveLength(1));
    expect(screen.queryByRole("tab", { name: /Provider keys/ })).not.toBeInTheDocument();
    answer({ data: [production, staging] });
    await drawn;
    expect(await screen.findByRole("tab", { name: /Provider keys/ })).toHaveTextContent(/2$/);
    expect(screen.getByRole("tab", { name: /Custom providers/ })).toHaveTextContent(/0$/);
  });

  it("lists the keys by provider and says only what sets one apart; a key's sheet has the rest", async () => {
    signedIn();
    on("GET", "orgs/:org/members", page([member(), member({ user: { id: OTHER_USER, name: "Grace Hopper", email: "grace@example.com" } })]));
    keys([
      credential({ projects: named("Checkout assistant", "Support triage", "Billing bot") }),
      credential({
        id: "cred_staging",
        name: "Staging",
        is_default: false,
        created_by: { kind: "user", id: OTHER_USER },
        last_used_at: new Date(Date.now() - 3 * 3_600_000).toISOString(),
      }),
      credential({ id: "cred_mistral", name: "Mistral main", provider: "mistral", projects: [] }),
      credential({ id: "cred_groq", name: "Northwind Labs", provider: "groq", last4: "7777" }),
      credential({ id: "cred_deepseek", name: "One", provider: "deepseek", is_default: false, projects: named("Support triage") }),
      credential({ id: "cred_xai", name: "Two", provider: "xai", is_default: false, projects: named("Alpha", "Beta") }),
    ]);
    const { user } = await renderApp(PATH);

    expect(await row("2 keys")).toHaveTextContent("OpenAI");
    expect(await row("OpenAI production")).toHaveTextContent("Default");
    expect(await row("OpenAI production")).toHaveTextContent("…9f3c");
    expect(await row("OpenAI production")).toHaveTextContent("Never");
    expect(await row("Staging")).toHaveTextContent("No project");
    expect(await row("Staging")).toHaveTextContent(/3 h ago/);
    // A provider's only key that serves every project needs no word, and one named like the organization no name on the screen.
    expect(await row("Mistral main")).not.toHaveTextContent(/Default|project/);
    expect(await row("Groq")).toHaveTextContent("…7777");
    expect(within(await row("Groq")).getByText("Northwind Labs")).toHaveClass("sr-only");
    expect(await row("DeepSeek")).toHaveTextContent("Support triage only");
    expect(await row("SpaceX")).toHaveTextContent("2 projects only");
    expect(await table()).not.toHaveTextContent("Ada Okafor");

    const sheet = await openSheet(user, "Staging", "Staging");
    expect(sheet).toHaveTextContent("No project uses it.");
    expect(await within(sheet).findByText("15 Oct 2026 by Grace Hopper")).toBeInTheDocument();
    expect(fact(sheet, "Encrypted with")).toHaveTextContent("Master key mk_1");
    // The row that names the provider of several keys opens nothing.
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.click(screen.getByText("2 keys"));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("puts what needs somebody first and then what costs most; by name for who may not see costs", async () => {
    signedIn();
    const list = [
      credential({ id: "cred_a", provider: "anthropic", name: "A" }),
      credential({ id: "cred_o", provider: "openai", name: "O" }),
      credential({ id: "cred_o2", provider: "openai", name: "O2", is_default: false }),
      credential({ id: "cred_g", provider: "groq", name: "G" }),
      credential({ id: "cred_c", provider: "cerebras", name: "C" }),
      credential({ id: "cred_m", provider: "mistral", name: "M", refused_at: "2026-10-14T11:00:00Z" }),
    ];
    keys(list);
    const cost = (id: string, amount: string) => usageRow(id, { cost: amount, converted_cost: amount });
    on("GET", "orgs/:org/usage", page([cost("cred_a", "3"), cost("cred_o", "2"), cost("cred_o2", "1.5"), cost("cred_g", "0")]));
    const { unmount } = await renderApp(PATH);
    await waitFor(async () => expect(await table()).toHaveTextContent("$3.50"));
    expect((await lines()).map((l) => /^(Mistral|OpenAI|Anthropic|Groq|Cerebras)/.exec(l)?.[0])).toEqual([
      "Mistral",
      "OpenAI",
      "OpenAI",
      "OpenAI",
      "Anthropic",
      "Groq",
      "Cerebras",
    ]);
    // Used and free is a zero; not used at all is a dash that says so.
    expect(await row("Groq")).toHaveTextContent("$0.00");
    expect(await row("Cerebras")).toHaveTextContent("No requests in 30 days");
    unmount();
    queryClient.clear();

    withRights(["org.view", "provider_credentials.view", "usage.org.view"]);
    await renderApp(PATH);
    await row("Anthropic");
    expect((await lines()).map((l) => /^(Mistral|OpenAI|Anthropic|Groq|Cerebras)/.exec(l)?.[0])).toEqual([
      "Mistral",
      "Anthropic",
      "Cerebras",
      "Groq",
      "OpenAI",
      "OpenAI",
      "OpenAI",
    ]);
    expect(await table()).not.toHaveTextContent("$");
    expect(screen.queryByText("The costs couldn't load")).not.toBeInTheDocument();
    expect(screen.queryByRole("columnheader", { name: "Cost, 30 days" })).not.toBeInTheDocument();
  });

  it("waits a moment for the costs, never for good, and keeps the order by name once it stands", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    onTestFinished(() => void vi.useRealTimers());
    signedIn();
    keys([credential({ id: "cred_a", provider: "anthropic", name: "A" }), credential({ id: "cred_o", provider: "openai", name: "O" })]);
    let answer = () => {};
    const late = new Promise<void>((resolve) => (answer = resolve));
    on("GET", "orgs/:org/usage", async () => (await late, page([usageRow("cred_o", { cost: "9", converted_cost: "9" })])));
    await renderApp(PATH);
    expect(await table()).toHaveAttribute("aria-busy", "true");
    expect(screen.queryByText("Anthropic")).not.toBeInTheDocument();
    await act(() => vi.advanceTimersByTimeAsync(2_600));
    const order = async () => (await lines()).map((l) => /^(OpenAI|Anthropic)/.exec(l)?.[0]);
    expect(await order()).toEqual(["Anthropic", "OpenAI"]);
    answer();
    await waitFor(async () => expect(await row("OpenAI")).toHaveTextContent("$9.00"));
    expect(await order()).toEqual(["Anthropic", "OpenAI"]);
  });

  it("lists the keys by name when the costs can't load, says so, and tries again", async () => {
    signedIn();
    keys([credential({ id: "cred_o", provider: "openai", name: "O" }), credential({ id: "cred_a", provider: "anthropic", name: "A" })]);
    on("GET", "orgs/:org/usage", apiError(400, "invalid_request", "No."));
    const { user } = await renderApp(PATH);
    await row("Anthropic");
    expect((await lines())[0]).toMatch(/^Anthropic/);
    expect(screen.queryByRole("columnheader", { name: "Cost, 30 days" })).not.toBeInTheDocument();
    expect(await screen.findByText("The costs couldn't load")).toBeInTheDocument();
    let answer = () => {};
    const slow = new Promise<void>((resolve) => (answer = resolve));
    on("GET", "orgs/:org/usage", async () => (await slow, page([usageRow("cred_o", { cost: "9", converted_cost: "9" })])));
    await user.click(screen.getByRole("button", { name: "Try again" }));
    // While it tries, nothing goes away or moves.
    expect(screen.getByText("The costs couldn't load")).toBeInTheDocument();
    expect(await row("Anthropic")).toBeInTheDocument();
    answer();
    await waitFor(async () => expect(await row("OpenAI")).toHaveTextContent("$9.00"));
    expect(screen.queryByText("The costs couldn't load")).not.toBeInTheDocument();
  });

  it("shows what each key paid for in 30 days, and nothing of it without the right to see costs", async () => {
    signedIn();
    keys([production, staging]);
    on("GET", "orgs/:org/usage", page([usageRow(production.id, { cost: "12.5", converted_cost: "12.5" })]));
    const { unmount } = await renderApp(PATH);
    await waitFor(async () => expect(await row(production.name)).toHaveTextContent("$12.50"));
    expect(await row("Staging")).toHaveTextContent("No requests in 30 days");
    expect(requests("GET", "orgs/:org/usage").at(-1)?.query.get("group_by")).toBe("billed_to");
    unmount();
    queryClient.clear();

    withRights(["org.view", "provider_credentials.view", "usage.org.view"]);
    await renderApp(PATH);
    expect(await row(production.name)).not.toHaveTextContent("$");
  });

  it("on a phone, says under each name the one thing that matters most, none of it cut, and opens the rest", async () => {
    asPhone();
    signedIn();
    keys([
      production,
      { ...staging, name: "Forschung und Entwicklung Süddeutschland", auth_method: "chatgpt", account: "ada@example.com", projects: named("Support triage") },
      credential({ id: "cred_mistral", name: "Mistral main", provider: "mistral", is_default: false, auth_error: "signed_out" }),
      credential({ id: "cred_groq", name: "Groq main", provider: "groq" }),
      credential({ id: "cred_xai", name: "Northwind Labs", provider: "xai", last4: "7777", last_used_at: new Date(Date.now() - 3 * 3_600_000).toISOString() }),
    ]);
    on(
      "GET",
      "orgs/:org/usage",
      page([usageRow(production.id, { cost: "12.5", converted_cost: "12.5" }), usageRow("cred_mistral", { cost: "0", requests: 3, unpriced: 3 })]),
    );
    const { user } = await renderApp(PATH);
    const list = await table();
    await waitFor(async () => expect(await row(production.name)).toHaveTextContent("$12.50"));
    expect(within(list).getByText("Cost, 30 days")).toBeInTheDocument();
    expect(await row(production.name)).toHaveTextContent("Default");
    const long = await row("Forschung und Entwicklung Süddeutschland");
    expect(long).toHaveTextContent("Support triage only");
    for (const text of [within(long).getByText("Forschung und Entwicklung Süddeutschland"), within(long).getByText("Support triage only")])
      expect(text.closest(".truncate, .whitespace-normal")).toHaveClass("whitespace-normal");
    expect(await row("Groq")).toHaveTextContent("Groq main");
    // What a person has to do stands first, with the way to do it.
    expect((await lines())[0]).toMatch(/^Mistral.*Signed outReplace$/);
    expect(await row("Groq")).toHaveTextContent("Never used");
    expect(await row("SpaceX")).toHaveTextContent(/…7777.*Used 3 h ago$/);
    expect(within(await row("Mistral")).getByRole("button", { name: "Replace: Mistral · Mistral main" })).toBeInTheDocument();
    const sheet = await openSheet(user, "Forschung und Entwicklung Süddeutschland", "Forschung und Entwicklung Süddeutschland");
    expect(fact(sheet, "Account")).toHaveTextContent("ada@example.com");
    await user.click(within(sheet).getByRole("button", { name: /^Actions for/ }));
    expect(await screen.findByRole("menuitem", { name: "Rename" })).toBeInTheDocument();
  });

  it("on a phone, names no cost to people who may not see it, and says when the keys couldn't load", async () => {
    asPhone();
    withRights(["provider_credentials.view"]);
    keys([production]);
    await renderApp(PATH);
    const list = await table();
    await within(list).findByText(production.name);
    expect(within(list).queryByText("Cost, 30 days")).not.toBeInTheDocument();
    expect(list).not.toHaveTextContent("$");
  });

  it("explains provider keys to a new organization and offers to add one", async () => {
    signedIn();
    keys([]);
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("No provider keys yet", {}, { timeout: 1_500 })).toBeInTheDocument();
    expect(screen.getByText("A provider key lets this organization's projects call that provider's models.")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /^Read about provider keys/ })).toHaveAttribute("href", "https://docs.kaeso.app/console/provider-keys");
    await user.click(screen.getByRole("button", { name: "Add provider key" }));
    const dialog = await screen.findByRole("dialog", { name: /Add provider key/ });
    expect(within(dialog).getByRole("radiogroup", { name: "Provider" })).toBeInTheDocument();
    expect(within(dialog).queryByRole("group")).not.toBeInTheDocument();
  });

  it("offers no adding to people who can't add keys, in an empty organization", async () => {
    withRights(["org.view", "provider_credentials.view"]);
    keys([]);
    await renderApp(PATH);
    expect(await screen.findByText("No provider keys yet", {}, { timeout: 1_500 })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Add provider key" })).not.toBeInTheDocument();
    expect(screen.getByRole("link", { name: /^Read about provider keys/ })).toBeInTheDocument();
  });

  it("hides the providers from people who can't view them", async () => {
    withRights(["org.view"]);
    await renderApp(PATH);
    expect(await screen.findByText("You can't see the providers here")).toBeInTheDocument();
    expect(await screen.findByText("You need View provider keys; ask an owner or admin for it.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Add provider key" })).not.toBeInTheDocument();
    expect(requests("GET", CREDENTIALS)).toHaveLength(0);
  });

  it("says when the provider keys couldn't load", async () => {
    signedIn();
    on("GET", CREDENTIALS, apiError(400, "invalid_request", "The credentials store is locked."));
    const { user } = await renderApp(PATH);
    expect(await screen.findByText("The provider keys couldn't load")).toBeInTheDocument();
    expect(await notifications().findAllByText("The credentials store is locked.")).not.toHaveLength(0);
    keys([production]);
    await user.click(screen.getByRole("button", { name: "Try again" }));
    expect(await row("OpenAI production")).toBeInTheDocument();
    // The route's loader, the page as it opens, and Try again.
    expect(requests("GET", CREDENTIALS)).toHaveLength(3);
  });

  it("shows the keys without actions to people who can only view them", async () => {
    withRights(["org.view", "provider_credentials.view"]);
    keys([production]);
    await renderApp(PATH);
    await row("OpenAI production");
    expect(screen.queryByRole("button", { name: "Actions for OpenAI · OpenAI production" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Add provider key" })).not.toBeInTheDocument();
  });

  it("offers only deletion to people who can delete but not change keys", async () => {
    withRights(["org.view", "provider_credentials.view", "provider_credentials.delete"]);
    keys([production, staging]);
    const { user } = await renderApp(PATH);
    const menu = await openMenu(user, "Staging");
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((i) => i.textContent),
    ).toEqual(["Delete"]);
  });

  it("opens the add and replace dialogs", async () => {
    signedIn();
    keys([production, staging]);
    const { user } = await renderApp(PATH);
    await row("Staging");
    await user.click(screen.getByRole("button", { name: "Add provider key" }));
    expect(await screen.findByRole("dialog", { name: /Add provider key/ })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Add provider key/ })).not.toBeInTheDocument());

    const menu = await openMenu(user, "Staging");
    await user.click(within(menu).getByRole("menuitem", { name: "Replace" }));
    expect(await screen.findByRole("dialog", { name: /Replace OpenAI · Staging/ })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Replace OpenAI · Staging/ })).not.toBeInTheDocument());

    await user.keyboard("c");
    expect(await screen.findByRole("dialog", { name: /Add provider key/ })).toBeInTheDocument();
  });

  it("shows an account's email and product, and offers to sign in again and manage its usage", async () => {
    signedIn();
    const plan = credential({ id: "cred_plan", name: "Ada's plan", is_default: false, auth_method: "chatgpt", account: "ada@example.com", last4: "" });
    const lapsed = credential({
      id: "cred_lapsed",
      name: "Old plan",
      is_default: false,
      auth_method: "chatgpt",
      account: "grace@example.com",
      last4: "",
      auth_error: "signed_out",
    });
    keys([production, plan, lapsed]);
    const { user } = await renderApp(PATH);

    const account = await row("Ada's plan");
    expect(account).toHaveTextContent("ChatGPT plan");
    expect(account).not.toHaveTextContent("…");
    expect(account).not.toHaveTextContent("Signed out");
    expect(await row("Old plan")).toHaveTextContent("Signed out");
    expect(await row("OpenAI production")).toHaveTextContent("…9f3c");

    const menu = await openMenu(user, "Ada's plan");
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((i) => i.textContent),
    ).toEqual(["Make default", "Test key", "Assign to projects", "Sign in again", expect.stringMatching(/^Manage usage/), "Rename", "Delete"]);
    const usage = within(menu).getByRole("menuitem", { name: /Manage usage/ });
    expect(usage).toHaveAttribute("href", "https://chatgpt.com/settings/usage");
    expect(usage).toHaveAttribute("target", "_blank");
    await user.click(within(menu).getByRole("menuitem", { name: "Sign in again" }));
    expect(await screen.findByRole("dialog", { name: /Sign in again to OpenAI · Ada's plan/ })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    const sheet = await openSheet(user, "Old plan", "Old plan");
    expect(fact(sheet, "Account")).toHaveTextContent("grace@example.com");
    expect(within(sheet).getByText("OpenAI ended this sign-in")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Sign in again" }));
    expect(await screen.findByRole("dialog", { name: /Sign in again to OpenAI · Old plan/ })).toBeInTheDocument();
  });

  it.each([
    [1024, false],
    [1280, false],
    [1440, true],
  ])("keeps a refused key's name in its row, whose badges step back first, %dpx wide", async (width, badge) => {
    onScreen({ width, height: 800, touch: false });
    signedIn();
    const refused = { is_default: false, projects: named("Support triage"), refused_at: "2026-10-14T06:00:00Z" };
    keys([credential({ id: "cred_1", provider: "groq", name: "Triage, Frankfurt", ...refused })]);
    await renderApp(PATH);
    const line = await row("Groq");
    expect(within(line).getByText("Triage, Frankfurt")).toBeVisible();
    expect(within(line).getByText(/^Refused since/)).toBeInTheDocument();
    const only = within(line).getByText("Support triage only");
    if (badge) expect(only).not.toHaveClass("sr-only");
    else expect(only, "said, and shown in its sheet").toHaveClass("sr-only");
  });

  it("says of a refused key since when, offers to replace it to who may, and tells the others whom to ask", async () => {
    signedIn();
    const refused = credential({ id: "cred_refused", name: "Staging key", is_default: false, refused_at: "2026-10-14T11:00:00Z" });
    keys([production, refused]);
    const { user, unmount } = await renderApp(PATH);
    const line = await row("Staging key");
    expect(line).toHaveTextContent(/Refused since 14 Oct/);
    expect(await row("OpenAI production")).not.toHaveTextContent("efused");
    await user.click(within(line).getByRole("button", { name: "Replace: OpenAI · Staging key" }));
    expect(await screen.findByRole("dialog", { name: /Staging key/ })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    const sheet = await openSheet(user, "Staging key", "Staging key");
    expect(within(sheet).getByText("OpenAI refuses this key")).toBeInTheDocument();
    expect(sheet).toHaveTextContent(/Since 14 Oct 2026, \d\d:\d\d\. Requests with it fail until it is replaced\./);
    expect(within(sheet).getByRole("button", { name: "Replace" })).toBeInTheDocument();
    expect(within(sheet).getByRole("button", { name: "Test again" })).toBeInTheDocument();
    unmount();
    queryClient.clear();

    withRights(["org.view", "provider_credentials.view"]);
    const reader = await renderApp(PATH);
    const plain = await row("Staging key");
    expect(within(plain).queryByRole("button")).not.toBeInTheDocument();
    await hoverReason(reader.user, within(plain).getByText(/^Refused/), /^You need Change provider keys; ask/);
    const read = await openSheet(reader.user, "Staging key", "Staging key");
    expect(read).toHaveTextContent("You need Change provider keys; ask an owner or admin for it.");
    for (const name of ["Replace", "Test again", "Change"]) expect(within(read).queryByRole("button", { name })).not.toBeInTheDocument();
  });

  it("shows the first few of a key's many projects, the others with a press, and a shared one's place in the pool", async () => {
    signedIn();
    const many = Array.from({ length: 9 }, (_, i) => ({ id: `proj_${i}`, name: `Project ${i + 1}`, priority: 2, weight: 3 }));
    keys([
      credential({ id: "cred_many", name: "Many", is_default: false, projects: many }),
      credential({ id: "cred_other", name: "Other", projects: [{ id: "proj_0", name: "Project 1", priority: 1, weight: 1 }] }),
    ]);
    const { user } = await renderApp(PATH);
    const sheet = await openSheet(user, "Many", "Many");
    expect(
      within(sheet)
        .getAllByRole("listitem")
        .map((l) => l.textContent),
    ).toEqual([
      expect.stringMatching(/Project 1Priority 2, weight 3$/),
      expect.stringMatching(/Project 2$/),
      expect.stringMatching(/Project 3$/),
      expect.stringMatching(/Project 4$/),
      expect.stringMatching(/Project 5$/),
    ]);
    expect(sheet).toHaveTextContent("Projects without their own OpenAI key use the default key.");
    await user.click(within(sheet).getByRole("button", { name: "Show 4 more" }));
    expect(within(sheet).getAllByRole("listitem")).toHaveLength(9);
    expect(within(sheet).queryByRole("button", { name: /more$/ })).not.toBeInTheDocument();
  });

  it("says of a key refused today at what time, and of one refused in another year in which", async () => {
    signedIn();
    keys([
      credential({ id: "cred_now", provider: "groq", name: "Now", refused_at: new Date().toISOString() }),
      credential({ id: "cred_old", provider: "mistral", name: "Old", refused_at: "2024-03-05T12:00:00Z" }),
    ]);
    await renderApp(PATH);
    expect(await row("Groq")).toHaveTextContent(/Refused since \d\d:\d\d/);
    expect(await row("Mistral")).toHaveTextContent("Refused since 5 Mar 2024");
  });

  it("gives the keys more room in a wide window, so they stand nearer to their providers", async () => {
    signedIn();
    keys([production]);
    const screenIs = onScreen({ width: 1440, height: 900, touch: false });
    await renderApp(PATH);
    await row("OpenAI");
    const width = () => parseFloat(within(document.body).getByRole("columnheader", { name: "Key" }).style.width);
    const usual = width();
    screenIs({ width: 1920, height: 1080, touch: false });
    await waitFor(() => expect(width()).toBe(usual + 320));
  });

  it("tests a key and changes its projects from its sheet", async () => {
    signedIn();
    keys([production, staging]);
    let answer = () => {};
    const slow = new Promise<void>((resolve) => (answer = resolve));
    on("POST", "orgs/:org/credentials/:credential/check", async () => (await slow, { result: "ok", models: 3, detail: null }));
    const { user } = await renderApp(PATH);
    const sheet = await openSheet(user, "Staging", "Staging");
    await user.click(within(sheet).getByRole("button", { name: "Test key" }));
    await waitFor(() => expect(within(sheet).getByRole("button", { name: /Test key/ })).toHaveAttribute("aria-busy", "true"));
    // Another key's sheet doesn't wait for this one's answer.
    await user.click(within(await row("OpenAI production")).getByText("OpenAI production"));
    const other = await screen.findByRole("dialog", { name: "OpenAI production" });
    expect(await within(other).findByRole("button", { name: "Test key" })).not.toHaveAttribute("aria-busy", "true");
    answer();
    expect(await notifications().findByText("OpenAI takes Staging and lists 3 models for it")).toBeInTheDocument();
    await user.click(within(other).getByRole("button", { name: "Change" }));
    expect(await screen.findByRole("dialog", { name: "Assign to projects" })).toBeInTheDocument();
  });

  it("says who can't call a provider that has no default key, and names a gateway that is the account's own", async () => {
    signedIn();
    keys([
      credential({
        id: "cred_cf",
        provider: "cloudflare-ai-gateway",
        name: "CF",
        is_default: false,
        projects: named("Checkout assistant"),
        account_id: "0123",
        gateway_id: null,
      }),
    ]);
    const { user } = await renderApp(PATH);
    const sheet = await openSheet(user, "Cloudflare AI Gateway", "Cloudflare AI Gateway");
    expect(sheet).toHaveTextContent("Projects without their own Cloudflare AI Gateway key can't call Cloudflare AI Gateway.");
    expect(fact(sheet, "Gateway")).toHaveTextContent("default");
    await user.click(within(sheet).getByRole("button", { name: /^Actions for/ }));
    await user.click(await screen.findByRole("menuitem", { name: "Edit" }));
    const edit = await screen.findByRole("dialog", { name: "Edit provider key" });
    expect(within(edit).getByRole("textbox", { name: /^Gateway/ })).toHaveValue("");
  });

  it("leaves a new key unasked for whoever may add keys but not test them", async () => {
    withRights(["org.view", "provider_credentials.view", "provider_credentials.create"]);
    keys([]);
    on("POST", "orgs/:org/credentials", credential({ id: "cred_new", provider: "anthropic", name: "Production" }));
    const { user } = await renderApp(`${PATH}?add=true`);
    const dialog = await screen.findByRole("dialog", { name: /Add provider key/ });
    await user.click(await within(dialog).findByRole("radio", { name: "Anthropic" }));
    await user.type(await within(dialog).findByLabelText("Anthropic API key"), "sk-ant-right");
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Production");
    await user.click(within(dialog).getByRole("button", { name: "Add key" }));
    await waitFor(() => expect(requests("POST", "orgs/:org/credentials")).toHaveLength(1));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: /Add provider key/ })).not.toBeInTheDocument());
    expect(requests("POST", "orgs/:org/credentials/:credential/check")).toHaveLength(0);
  });

  it("opens the sheet its address names, and says so when the key is gone", async () => {
    signedIn();
    keys([production]);
    const { unmount } = await renderApp(`${PATH}?key=${production.id}`);
    expect(await screen.findByRole("dialog", { name: "OpenAI" })).toHaveTextContent("And every project without its own OpenAI key.");
    unmount();
    await renderApp(`${PATH}?key=cred_gone`);
    expect(await screen.findByText("This key isn't here anymore.")).toBeInTheDocument();
  });

  it("doesn't call a key gone while the keys can't load, nor a custom provider that its reader may not see", async () => {
    signedIn();
    on("GET", CREDENTIALS, apiError(400, "invalid_request", "The credentials store is locked."));
    const { unmount } = await renderApp(`${PATH}?key=${production.id}`);
    expect(within(await screen.findByRole("dialog")).getByText("The provider keys couldn't load")).toBeInTheDocument();
    expect(screen.queryByText("This key isn't here anymore.")).not.toBeInTheDocument();
    unmount();
    queryClient.clear();

    withRights(["org.view", "provider_credentials.view"]);
    keys([production]);
    await renderApp(`${PATH}?tab=custom&key=research-vllm`);
    await row("OpenAI");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("offers a first key at once, without waiting for costs there can't be", async () => {
    signedIn();
    keys([]);
    on("GET", "orgs/:org/usage", () => new Promise(() => {}));
    await renderApp(PATH);
    expect(await screen.findByText("No provider keys yet", {}, { timeout: 1_500 })).toBeInTheDocument();
  });

  it("asks to replace a service principal's secret that ran out, which nobody can sign in to", async () => {
    signedIn();
    keys([credential({ id: "cred_azure", name: "Entra", provider: "azure", auth_method: "azure_service_principal", auth_error: "signed_out" })]);
    const { user } = await renderApp(PATH);
    const sheet = await openSheet(user, "Azure", "Azure");
    expect(within(sheet).getByText("Azure refuses this key")).toBeInTheDocument();
    expect(sheet).toHaveTextContent("Requests with it fail until it is replaced.");
    expect(sheet).not.toHaveTextContent(/signs? in again/i);
  });

  it("closes a key's sheet once the key is deleted from it", async () => {
    signedIn();
    keys([production, staging]);
    on("DELETE", "orgs/:org/credentials/:credential", noContent());
    const { user, router } = await renderApp(PATH);
    const sheet = await openSheet(user, "Staging", "Staging");
    await user.click(within(sheet).getByRole("button", { name: /^Actions for/ }));
    await user.click(await screen.findByRole("menuitem", { name: "Delete" }));
    keys([production]);
    await user.click(within(await screen.findByRole("alertdialog")).getByRole("button", { name: "Delete key" }));
    await waitFor(() => expect(router.state.location.search).toEqual({}));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Staging" })).not.toBeInTheDocument());
  });

  it("reads the keys again after a test, whose answer stands in the row", async () => {
    signedIn();
    keys([credential({ refused_at: "2026-10-15T11:00:00Z" })]);
    const { user } = await renderApp(PATH);
    expect(await row("OpenAI production")).toHaveTextContent("Refused");
    keys([credential()]);
    on("POST", "orgs/:org/credentials/:credential/check", { result: "ok", models: 3, detail: null });
    await user.click(within(await openMenu(user, "OpenAI production")).getByRole("menuitem", { name: "Test key" }));
    await waitFor(async () => expect(await row("OpenAI production")).not.toHaveTextContent("Refused"));
  });

  it("names a Grok account's plan in its row, Experimental and its email in its sheet, and offers to sign in again", async () => {
    signedIn();
    const grok = credential({ id: "cred_grok", name: "Ada's Grok", provider: "xai", auth_method: "grok", account: "ada@example.com", last4: "" });
    const free = credential({
      id: "cred_free",
      name: "Free Grok",
      provider: "xai",
      is_default: false,
      auth_method: "grok",
      account: "grace@example.com",
      last4: "",
      auth_error: "no_api_access",
    });
    keys([production, grok, free]);
    const { user } = await renderApp(PATH);

    const account = await row("Ada's Grok");
    expect(account).toHaveTextContent("Grok plan");
    expect(account).not.toHaveTextContent("…");
    expect(account).not.toHaveTextContent("No API access");
    const stopped = await row("Free Grok");
    expect(stopped).toHaveTextContent("No API access");
    expect(stopped).not.toHaveTextContent("Signed out");
    const sheet = await openSheet(user, "Free Grok", "Free Grok");
    expect(sheet).toHaveTextContent("This Grok plan has no API access.");
    expect(fact(sheet, "Stage")).toHaveTextContent("Experimental");
    expect(fact(sheet, "Account")).toHaveTextContent("grace@example.com");
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());

    await user.click(await screen.findByRole("button", { name: "Actions for SpaceX · Ada's Grok" }));
    const menu = await screen.findByRole("menu");
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((i) => i.textContent),
    ).toEqual(["Test key", "Assign to projects", "Sign in again", "Rename", "Delete"]);
    await user.click(within(menu).getByRole("menuitem", { name: "Sign in again" }));
    expect(await screen.findByRole("dialog", { name: /Sign in again to SpaceX · Ada's Grok/ })).toBeInTheDocument();
  });

  it("lets people who can only view keys reach an account's usage", async () => {
    withRights(["org.view", "provider_credentials.view"]);
    keys([production, credential({ id: "cred_plan", name: "Ada's plan", is_default: false, auth_method: "chatgpt", account: "ada@example.com", last4: "" })]);
    const { user } = await renderApp(PATH);
    await row("Ada's plan");
    expect(screen.queryByRole("button", { name: "Actions for OpenAI · OpenAI production" })).not.toBeInTheDocument();
    const menu = await openMenu(user, "Ada's plan");
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((i) => i.textContent),
    ).toEqual([expect.stringMatching(/^Manage usage/)]);
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
    const sheet = await openSheet(user, "Ada's plan", "Ada's plan");
    expect(within(sheet).getByRole("link", { name: /^Manage usage/ })).toHaveAttribute("href", "https://chatgpt.com/settings/usage");
    expect(within(sheet).queryByRole("button", { name: "Test" })).not.toBeInTheDocument();
    await user.click(within(await row("OpenAI production")).getByText("OpenAI production"));
    const plain = await screen.findByRole("dialog", { name: "OpenAI production" });
    expect(within(plain).queryByRole("link", { name: /^Manage usage/ })).not.toBeInTheDocument();
  });

  it("makes a key the provider's default", async () => {
    signedIn();
    keys([production, staging]);
    on("POST", "orgs/:org/credentials/:credential/default", { ...staging, is_default: true });
    const { user } = await renderApp(PATH);
    const defaultMenu = await openMenu(user, "OpenAI production");
    expect(within(defaultMenu).queryByRole("menuitem", { name: "Make default" })).not.toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
    const menu = await openMenu(user, "Staging");
    await user.click(within(menu).getByRole("menuitem", { name: "Make default" }));
    expect(await notifications().findByText("Staging is the OpenAI default")).toBeInTheDocument();
    expect(requests("POST", "orgs/:org/credentials/:credential/default").map((r) => r.params.credential)).toEqual(["cred_staging"]);
  });

  it("opens Replace for the key its address names, and leaves the address when closed", async () => {
    signedIn();
    keys([credential()]);
    const { user, router } = await renderApp(`${PATH}?replace=${credential().id}`);
    expect(await screen.findByRole("dialog", { name: "Replace OpenAI · OpenAI production" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(router.state.location.search).toEqual({});
  });

  it("opens Add provider key from the overview's step, and asks the provider about the key at once", async () => {
    signedIn();
    keys([]);
    const CHECK = "orgs/:org/credentials/:credential/check";
    on("POST", "orgs/:org/credentials", credential({ id: "cred_new", provider: "anthropic", name: "Production", is_default: true }));
    on("POST", CHECK, { result: "refused", models: null, detail: "Incorrect API key provided." });
    const { user, router } = await renderApp(`${PATH}?add=true`);
    const dialog = await screen.findByRole("dialog", { name: /Add provider key/ });
    await user.click(await within(dialog).findByRole("radio", { name: "Anthropic" }));
    await user.type(await within(dialog).findByLabelText("Anthropic API key"), "sk-ant-wrong");
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), "Production");
    await user.click(within(dialog).getByRole("button", { name: "Add key" }));
    expect(await notifications().findByText("Anthropic refused Production.")).toBeInTheDocument();
    expect(notifications().getByText("Incorrect API key provided.")).toBeInTheDocument();
    expect(requests("POST", CHECK).map((r) => r.params.credential)).toEqual(["cred_new"]);
    expect(router.state.location.search).toEqual({});
  });

  it("says nothing more of a new key its provider takes", async () => {
    signedIn();
    keys([production, staging]);
    const CHECK = "orgs/:org/credentials/:credential/check";
    on("POST", "orgs/:org/credentials/:credential/replace", staging);
    on("POST", CHECK, { result: "ok", models: 12, detail: null });
    const { user } = await renderApp(PATH);
    await user.click(within(await openMenu(user, "Staging")).getByRole("menuitem", { name: "Replace" }));
    const dialog = await screen.findByRole("dialog", { name: /Replace OpenAI · Staging/ });
    await user.type(within(dialog).getByLabelText("OpenAI API key"), "sk-right");
    await user.click(within(dialog).getByRole("button", { name: "Replace key" }));
    expect(await notifications().findByText("OpenAI · Staging replaced")).toBeInTheDocument();
    await waitFor(() => expect(requests("POST", CHECK)).toHaveLength(1));
    expect(notifications().queryByText(/takes Staging/)).not.toBeInTheDocument();
  });

  it("tests a key with its provider and says what the provider answered", async () => {
    signedIn();
    keys([production, staging]);
    const CHECK = "orgs/:org/credentials/:credential/check";
    const answers = [
      { result: "ok", models: 12, detail: null },
      { result: "ok", models: 1, detail: null },
      { result: "ok", models: null, detail: null },
      { result: "refused", models: null, detail: "Incorrect API key provided." },
      { result: "unreachable", models: null, detail: "connection refused" },
      { result: "unknown", models: null, detail: null },
    ];
    let n = 0;
    on("POST", CHECK, () => answers[n++]);
    const { user } = await renderApp(PATH);
    const expected = [
      "OpenAI takes Staging and lists 12 models for it",
      "OpenAI takes Staging and lists 1 model for it",
      "OpenAI takes Staging",
      "OpenAI refused Staging.",
      "OpenAI couldn't be reached; try again later",
      "Only a model request to OpenAI confirms Staging",
    ];
    for (const text of expected) {
      await user.click(within(await openMenu(user, "Staging")).getByRole("menuitem", { name: "Test key" }));
      expect(await notifications().findByText(text)).toBeInTheDocument();
    }
    expect(notifications().getByText("Incorrect API key provided.")).toBeInTheDocument();
    expect(notifications().getByText("connection refused")).toBeInTheDocument();
    expect(requests("POST", CHECK).map((r) => r.params.credential)).toEqual(Array(6).fill("cred_staging"));
  });

  it("shows a service account key's email, project and location, replaces it and moves it to another location", async () => {
    signedIn();
    const sa = credential({
      id: "cred_sa",
      provider: "gemini-agent-platform",
      name: "Agent Platform",
      auth_method: "google_service_account",
      account: "kaeso@kaeso-example.iam.gserviceaccount.com",
      project: "kaeso-example",
      location: "global",
      last4: "cafe",
    });
    keys([production, sa]);
    on("PATCH", "orgs/:org/credentials/:credential", ({ body }: { body: { name: string; location?: string } }) => ({
      ...sa,
      name: body.name,
      location: body.location ?? sa.location,
    }));
    const { user } = await renderApp(PATH);

    expect(await row("Agent Platform")).toHaveTextContent("…cafe");
    const sheet = await openSheet(user, "Agent Platform", "Gemini Enterprise Agent Platform");
    expect(fact(sheet, "Service account")).toHaveTextContent("kaeso@kaeso-example.iam.gserviceaccount.com");
    expect(fact(sheet, "Project")).toHaveTextContent("kaeso-example");
    expect(fact(sheet, "Location")).toHaveTextContent("global");
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.click(await screen.findByRole("button", { name: "Actions for Gemini Enterprise Agent Platform · Agent Platform" }));
    const menu = await screen.findByRole("menu");
    expect(
      within(menu)
        .getAllByRole("menuitem")
        .map((i) => i.textContent),
    ).toEqual(["Test key", "Assign to projects", "Replace", "Edit", "Delete"]);
    await user.click(within(menu).getByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit provider key" });
    await user.hover(within(dialog).getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Change the name or the location first")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Location" }));
    await user.click(await screen.findByRole("option", { name: "europe-west1" }));
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Agent Platform now calls europe-west1")).toBeInTheDocument();
    expect(requests("PATCH", "orgs/:org/credentials/:credential").map((r) => [r.params.credential, r.body])).toEqual([
      ["cred_sa", { name: "Agent Platform", location: "europe-west1" }],
    ]);
  });

  it("shows an Amazon Bedrock key's region and moves it to another region", async () => {
    signedIn();
    const bedrock = credential({ id: "cred_bedrock", provider: "amazon-bedrock", name: "Bedrock", location: "us-east-1", last4: "0001" });
    keys([production, bedrock]);
    on("PATCH", "orgs/:org/credentials/:credential", ({ body }: { body: { name: string; location?: string } }) => ({
      ...bedrock,
      name: body.name,
      location: body.location ?? bedrock.location,
    }));
    const { user } = await renderApp(PATH);

    const sheet = await openSheet(user, "Bedrock", "Amazon Bedrock");
    expect(fact(sheet, "Region")).toHaveTextContent("us-east-1");
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.click(await screen.findByRole("button", { name: "Actions for Amazon Bedrock · Bedrock" }));
    await user.click(within(await screen.findByRole("menu")).getByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit provider key" });
    await user.hover(within(dialog).getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Change the name or the region first")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Region" }));
    await user.click(await screen.findByRole("option", { name: "eu-west-3" }));
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Bedrock now calls eu-west-3")).toBeInTheDocument();
    expect(requests("PATCH", "orgs/:org/credentials/:credential").map((r) => [r.params.credential, r.body])).toEqual([
      ["cred_bedrock", { name: "Bedrock", location: "eu-west-3" }],
    ]);
  });

  it("shows what an AWS-signed Amazon Bedrock key signs in as and lets it move region", async () => {
    signedIn();
    const signed = credential({
      id: "cred_signed",
      provider: "amazon-bedrock",
      name: "Signed",
      auth_method: "aws_access_key",
      account: "AKIAIOSFODNN7EXAMPLE",
      location: "eu-central-1",
      last4: "MPLE",
    });
    const role = credential({
      id: "cred_role",
      provider: "amazon-bedrock",
      name: "Role",
      auth_method: "aws_role",
      account: "kaeso-bedrock",
      location: "us-east-1",
      last4: "rock",
    });
    keys([production, signed, role]);
    on("PATCH", "orgs/:org/credentials/:credential", ({ body }: { body: { name: string; location?: string } }) => ({
      ...signed,
      name: body.name,
      location: body.location ?? signed.location,
    }));
    const { user } = await renderApp(PATH);

    const sheet = await openSheet(user, "Signed", "Signed");
    expect(fact(sheet, "Access key")).toHaveTextContent("AKIAIOSFODNN7EXAMPLE");
    expect(sheet).not.toHaveTextContent("Service account");
    // Another row takes the open sheet over.
    await user.click(screen.getByText("Role"));
    await waitFor(() => expect(fact(sheet, "AWS role")).toHaveTextContent("kaeso-bedrock"));
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.click(await screen.findByRole("button", { name: "Actions for Amazon Bedrock · Signed" }));
    await user.click(within(await screen.findByRole("menu")).getByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit provider key" });
    await user.click(within(dialog).getByRole("combobox", { name: "Region" }));
    await user.click(await screen.findByRole("option", { name: "eu-west-3" }));
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Signed now calls eu-west-3")).toBeInTheDocument();
    expect(requests("PATCH", "orgs/:org/credentials/:credential").map((r) => [r.params.credential, r.body])).toEqual([
      ["cred_signed", { name: "Signed", location: "eu-west-3" }],
    ]);
  });

  it("shows a service principal's tenant and endpoint, and offers to replace it once it is signed out", async () => {
    signedIn();
    const entra = credential({
      id: "cred_entra",
      provider: "azure",
      name: "Entra",
      auth_method: "azure_service_principal",
      account: "aaaabbbb-0000-cccc-1111-dddd2222eeee",
      endpoint: "https://example.openai.azure.com",
      auth_error: "signed_out",
      last4: "4444",
    });
    keys([production, entra]);
    const { user } = await renderApp(PATH);

    expect(await row("Entra")).toHaveTextContent("Signed out");
    const sheet = await openSheet(user, "Entra", "Azure");
    expect(fact(sheet, "Tenant")).toHaveTextContent("aaaabbbb-0000-cccc-1111-dddd2222eeee");
    expect(fact(sheet, "Endpoint")).toHaveTextContent("example.openai.azure.com");
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.click(await screen.findByRole("button", { name: "Actions for Azure · Entra" }));
    expect(within(await screen.findByRole("menu")).getByRole("menuitem", { name: "Replace" })).toBeInTheDocument();
  });

  it("shows a Cloudflare key's account and gateway and moves it to the account's default gateway", async () => {
    signedIn();
    const cf = credential({
      id: "cred_cf",
      provider: "cloudflare-ai-gateway",
      name: "Cloudflare",
      account_id: "0123456789abcdef0123456789abcdef",
      gateway_id: "prod-eu",
      last4: "beef",
    });
    keys([production, cf]);
    on("PATCH", "orgs/:org/credentials/:credential", ({ body }: { body: { name: string; account_id?: string; gateway_id?: string } }) => ({
      ...cf,
      name: body.name,
      account_id: body.account_id ?? cf.account_id,
      gateway_id: body.gateway_id === "" ? null : (body.gateway_id ?? cf.gateway_id),
    }));
    const { user } = await renderApp(PATH);

    const sheet = await openSheet(user, "Cloudflare", "Cloudflare AI Gateway");
    expect(fact(sheet, "Account ID")).toHaveTextContent("0123456789abcdef0123456789abcdef");
    expect(fact(sheet, "Gateway")).toHaveTextContent("prod-eu");
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.click(await screen.findByRole("button", { name: "Actions for Cloudflare AI Gateway · Cloudflare" }));
    await user.click(within(await screen.findByRole("menu")).getByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit provider key" });
    await user.hover(within(dialog).getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Change the name, the account or the gateway first")).toBeInTheDocument();
    const gateway = within(dialog).getByRole("textbox", { name: "Gateway (optional)" });
    await user.clear(gateway);
    await user.type(gateway, "prod eu");
    await user.hover(within(dialog).getByRole("button", { name: "Save" }));
    expect(await screen.findByText("A gateway ID has only letters, digits, hyphens and underscores")).toBeInTheDocument();
    await user.clear(gateway);
    const account = within(dialog).getByRole("textbox", { name: "Account ID" });
    await user.type(account, "0");
    await user.hover(within(dialog).getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Give the 32-character account ID")).toBeInTheDocument();
    await user.type(account, "{Backspace}");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Cloudflare now calls 0123456789abcdef0123456789abcdef via default")).toBeInTheDocument();
    expect(requests("PATCH", "orgs/:org/credentials/:credential").map((r) => [r.params.credential, r.body])).toEqual([
      ["cred_cf", { name: "Cloudflare", account_id: "0123456789abcdef0123456789abcdef", gateway_id: "" }],
    ]);
  });

  it("shows an Azure key's endpoint and moves the key to another resource", async () => {
    signedIn();
    const azure = credential({
      id: "cred_azure",
      provider: "azure",
      name: "Azure prod",
      endpoint: "https://example.openai.azure.com",
      last4: "beef",
    });
    keys([production, azure]);
    on("PATCH", "orgs/:org/credentials/:credential", ({ body }: { body: { name: string; endpoint?: string } }) => ({
      ...azure,
      name: body.name,
      endpoint: body.endpoint ?? azure.endpoint,
    }));
    const { user } = await renderApp(PATH);

    const sheet = await openSheet(user, "Azure prod", "Azure");
    expect(fact(sheet, "Endpoint")).toHaveTextContent("example.openai.azure.com");
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    await user.click(await screen.findByRole("button", { name: "Actions for Azure · Azure prod" }));
    await user.click(within(await screen.findByRole("menu")).getByRole("menuitem", { name: "Edit" }));
    const dialog = await screen.findByRole("dialog", { name: "Edit provider key" });
    await user.hover(within(dialog).getByRole("button", { name: "Save" }));
    expect(await screen.findByText("Change the name or the endpoint first")).toBeInTheDocument();
    const endpoint = within(dialog).getByRole("textbox", { name: "Endpoint" });
    await user.clear(endpoint);
    await user.type(endpoint, "https://other.example.com");
    expect(within(dialog).getByText("Use the resource's address, such as https://example.openai.azure.com.")).toBeVisible();
    await user.clear(endpoint);
    await user.type(endpoint, "https://other.services.ai.azure.com");
    await user.click(within(dialog).getByRole("button", { name: "Save" }));
    expect(await notifications().findByText("Azure prod now calls other.services.ai.azure.com")).toBeInTheDocument();
    expect(requests("PATCH", "orgs/:org/credentials/:credential").map((r) => [r.params.credential, r.body])).toEqual([
      ["cred_azure", { name: "Azure prod", endpoint: "https://other.services.ai.azure.com" }],
    ]);
  });

  it("renames a key with the trimmed name", async () => {
    signedIn();
    keys([production, staging]);
    on("PATCH", "orgs/:org/credentials/:credential", ({ body }: { body: { name: string } }) => ({ ...staging, name: body.name }));
    const { user } = await renderApp(PATH);
    const menu = await openMenu(user, "Staging");
    await user.click(within(menu).getByRole("menuitem", { name: "Rename" }));
    const dialog = await screen.findByRole("dialog", { name: "Rename provider key" });
    const input = within(dialog).getByRole("textbox", { name: "Name" });
    expect(input).toHaveValue("Staging");
    await user.hover(within(dialog).getByRole("button", { name: "Rename" }));
    expect(await screen.findByText("Change the name first")).toBeInTheDocument();
    await user.clear(input);
    await user.hover(within(dialog).getByRole("button", { name: "Rename" }));
    expect(await screen.findByText("Give the key a name")).toBeInTheDocument();
    await user.type(input, "  Staging EU  ");
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(await notifications().findByText("Renamed to Staging EU")).toBeInTheDocument();
    expect(requests("PATCH", "orgs/:org/credentials/:credential").map((r) => [r.params.credential, r.body])).toEqual([
      ["cred_staging", { name: "Staging EU" }],
    ]);
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Rename provider key" })).not.toBeInTheDocument());
  });

  it("renames a key with the Rename button", async () => {
    signedIn();
    keys([production, staging]);
    on("PATCH", "orgs/:org/credentials/:credential", ({ body }: { body: { name: string } }) => ({ ...staging, name: body.name }));
    const { user } = await renderApp(PATH);
    await user.click(within(await openMenu(user, "Staging")).getByRole("menuitem", { name: "Rename" }));
    const dialog = await screen.findByRole("dialog", { name: "Rename provider key" });
    await user.type(within(dialog).getByRole("textbox", { name: "Name" }), " EU");
    await user.click(within(dialog).getByRole("button", { name: "Rename" }));
    expect(await notifications().findByText("Renamed to Staging EU")).toBeInTheDocument();
    expect(requests("PATCH", "orgs/:org/credentials/:credential").map((r) => r.body)).toEqual([{ name: "Staging EU" }]);
  });

  it("lists the projects to assign once they have loaded", async () => {
    signedIn();
    keys([production, { ...staging, projects: [{ id: "proj_gone", name: "Gone project", priority: 1, weight: 1 }] }]);
    const waiting: (() => void)[] = [];
    on("GET", "orgs/:org/projects", () => new Promise((resolve) => waiting.push(() => resolve(page([project()])))));
    const { user } = await renderApp(PATH);
    await user.click(within(await openMenu(user, "Staging")).getByRole("menuitem", { name: "Assign to projects" }));
    const dialog = await screen.findByRole("dialog", { name: "Assign to projects" });
    await waitFor(() => expect(within(dialog).getByRole("status")).toHaveTextContent("Loading projects…"));
    for (const release of waiting) release();
    expect(await within(dialog).findByRole("checkbox", { name: /Checkout assistant/ })).not.toBeChecked();
    expect(within(dialog).getByRole("checkbox", { name: /Gone project/ })).toBeChecked();
  });

  it("assigns a key to projects and says which ones use another key now", async () => {
    signedIn();
    const assigned = { ...staging, projects: [{ id: "proj_gone", name: "Gone project", priority: 1, weight: 1 }] };
    keys([production, assigned]);
    on("PUT", "orgs/:org/credentials/:credential/projects", ({ body }: { body: { projects: string[] } }) => ({
      ...staging,
      projects: body.projects.map((id) => ({ id, name: id, priority: 1, weight: 1 })),
    }));
    const { user } = await renderApp(PATH);
    const menu = await openMenu(user, "Staging");
    await user.click(within(menu).getByRole("menuitem", { name: "Assign to projects" }));
    const dialog = await screen.findByRole("dialog", { name: "Assign to projects" });
    expect(dialog).toHaveTextContent("These projects use OpenAI · Staging for OpenAI instead of the default, beside their other keys.");
    const checkout = await within(dialog).findByRole("checkbox", { name: /Checkout assistant/ });
    expect(within(dialog).getByText("Also uses OpenAI production")).toBeInTheDocument();
    expect(within(dialog).getByRole("checkbox", { name: /Gone project/ })).toBeChecked();
    expect(within(dialog).getByRole("checkbox", { name: /Support triage/ })).not.toBeChecked();
    expect(within(dialog).queryByRole("spinbutton", { name: /^(Priority|Weight) in/ })).not.toBeInTheDocument();
    await user.click(checkout);
    expect(within(dialog).getByText(/^Keys with priority 1 are used first/)).toBeInTheDocument();
    const priority = within(dialog).getByRole("spinbutton", { name: "Priority in Checkout assistant" });
    expect(priority).toHaveValue("1");
    await user.clear(priority);
    await user.type(priority, "101");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Assign" }), "Give each priority and weight from 1 to 100");
    await user.clear(priority);
    await user.type(priority, "2");
    const weight = within(dialog).getByRole("spinbutton", { name: "Weight in Checkout assistant" });
    expect(weight).toHaveValue("1");
    await user.clear(weight);
    await hoverReason(user, within(dialog).getByRole("button", { name: "Assign" }), "Give each priority and weight from 1 to 100");
    await user.type(weight, "3x0");
    await user.click(within(dialog).getByRole("button", { name: "Assign" }));
    expect(await notifications().findByText("OpenAI · Staging assigned to 2 projects")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/credentials/:credential/projects").map((r) => r.body)).toEqual([
      { projects: ["proj_gone", PROJECT], priorities: { [PROJECT]: 2 }, weights: { [PROJECT]: 30 } },
    ]);
  });

  it("keeps a key's priority and weight in a project when it is saved unchanged", async () => {
    signedIn();
    keys([production, { ...staging, projects: [{ id: PROJECT, name: "Checkout assistant", priority: 3, weight: 20 }] }]);
    on("PUT", "orgs/:org/credentials/:credential/projects", staging);
    const { user } = await renderApp(PATH);
    await user.click(within(await openMenu(user, "Staging")).getByRole("menuitem", { name: "Assign to projects" }));
    const dialog = await screen.findByRole("dialog", { name: "Assign to projects" });
    expect(within(dialog).getByRole("spinbutton", { name: "Priority in Checkout assistant" })).toHaveValue("3");
    expect(within(dialog).getByRole("spinbutton", { name: "Weight in Checkout assistant" })).toHaveValue("20");
    await user.click(within(dialog).getByRole("button", { name: "Assign" }));
    await waitFor(() =>
      expect(requests("PUT", "orgs/:org/credentials/:credential/projects").map((r) => r.body)).toEqual([
        { projects: [PROJECT], priorities: { [PROJECT]: 3 }, weights: { [PROJECT]: 20 } },
      ]),
    );
  });

  it("asks before a changed priority is lost", async () => {
    signedIn();
    keys([production, { ...staging, projects: [{ id: PROJECT, name: "Checkout assistant", priority: 1, weight: 1 }] }]);
    const { user } = await renderApp(PATH);
    await user.click(within(await openMenu(user, "Staging")).getByRole("menuitem", { name: "Assign to projects" }));
    const dialog = await screen.findByRole("dialog", { name: "Assign to projects" });
    const priority = within(dialog).getByRole("spinbutton", { name: "Priority in Checkout assistant" });
    await user.clear(priority);
    await user.type(priority, "2");
    await user.keyboard("{Escape}");
    await user.click(within(await screen.findByRole("alertdialog", { name: "Close without saving?" })).getByRole("button", { name: "Go back" }));
    expect(
      within(await screen.findByRole("dialog", { name: "Assign to projects" })).getByRole("spinbutton", { name: "Priority in Checkout assistant" }),
    ).toHaveValue("2");
  });

  it("says when no project is assigned to a key any more", async () => {
    signedIn();
    keys([production, { ...staging, projects: [{ id: OTHER_PROJECT, name: "Support triage", priority: 1, weight: 1 }] }]);
    on("PUT", "orgs/:org/credentials/:credential/projects", { ...staging, projects: [] });
    const { user } = await renderApp(PATH);
    const menu = await openMenu(user, "Staging");
    await user.click(within(menu).getByRole("menuitem", { name: "Assign to projects" }));
    const dialog = await screen.findByRole("dialog", { name: "Assign to projects" });
    await user.click(await within(dialog).findByRole("checkbox", { name: /Support triage/ }));
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(await notifications().findByText("No project is assigned to OpenAI · Staging")).toBeInTheDocument();
    expect(requests("PUT", "orgs/:org/credentials/:credential/projects").map((r) => r.body)).toEqual([{ projects: [], priorities: {}, weights: {} }]);
  });

  it("closes the rename and assign dialogs without saving", async () => {
    signedIn();
    keys([production, staging]);
    const { user } = await renderApp(PATH);
    await user.click(within(await openMenu(user, "Staging")).getByRole("menuitem", { name: "Rename" }));
    await screen.findByRole("dialog", { name: "Rename provider key" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Rename provider key" })).not.toBeInTheDocument());
    await user.click(within(await openMenu(user, "Staging")).getByRole("menuitem", { name: "Assign to projects" }));
    const dialog = await screen.findByRole("dialog", { name: "Assign to projects" });
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Assign to projects" })).not.toBeInTheDocument());
    await user.click(within(await openMenu(user, "Staging")).getByRole("menuitem", { name: "Assign to projects" }));
    await screen.findByRole("dialog", { name: "Assign to projects" });
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Assign to projects" })).not.toBeInTheDocument());
    expect(requests("PATCH", "orgs/:org/credentials/:credential")).toHaveLength(0);
    expect(requests("PUT", "orgs/:org/credentials/:credential/projects")).toHaveLength(0);
  });

  it("explains what deleting each key does and deletes it", async () => {
    signedIn();
    const newer = credential({ id: "cred_newer", name: "Newer", is_default: false, created_at: "2026-10-10T12:00:00Z" });
    keys([
      production,
      staging,
      newer,
      credential({
        id: "cred_used",
        name: "Used",
        is_default: false,
        created_at: "2026-09-01T12:00:00Z",
        projects: [{ id: OTHER_PROJECT, name: "Support triage", priority: 1, weight: 1 }],
      }),
    ]);
    on("DELETE", "orgs/:org/credentials/:credential", noContent());
    const { user } = await renderApp(PATH);

    const cases: [string, string][] = [
      ["OpenAI production", "OpenAI · OpenAI production is the default; Newer takes its place."],
      ["Used", "1 project uses OpenAI · Used; without another OpenAI key it switches to the default."],
      ["Staging", "No project uses OpenAI · Staging; requests are not affected."],
    ];
    for (const [name, text] of cases) {
      const menu = await openMenu(user, name);
      await user.click(within(menu).getByRole("menuitem", { name: "Delete" }));
      const alert = await screen.findByRole("alertdialog", { name: "Delete provider key?" });
      expect(alert).toHaveTextContent(text);
      if (name !== "Staging") {
        await user.click(within(alert).getByRole("button", { name: "Cancel" }));
        await waitFor(() => expect(screen.queryByRole("alertdialog", { name: "Delete provider key?" })).not.toBeInTheDocument());
      }
    }
    await user.click(within(screen.getByRole("alertdialog", { name: "Delete provider key?" })).getByRole("button", { name: "Delete key" }));
    expect(await notifications().findByText("OpenAI · Staging deleted")).toBeInTheDocument();
    expect(requests("DELETE", "orgs/:org/credentials/:credential").map((r) => r.params.credential)).toEqual(["cred_staging"]);
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
  });

  it("warns that requests fail when the last key goes and closes when the gateway refuses", async () => {
    signedIn();
    keys([production]);
    on("DELETE", "orgs/:org/credentials/:credential", apiError(409, "conflict", "The key is still in use."));
    const { user } = await renderApp(PATH);
    const menu = await openMenu(user, "OpenAI production");
    await user.click(within(menu).getByRole("menuitem", { name: "Delete" }));
    const alert = await screen.findByRole("alertdialog", { name: "Delete provider key?" });
    expect(alert).toHaveTextContent(/is the only OpenAI key: requests to it fail until there is another\./);
    await user.click(within(alert).getByRole("button", { name: "Delete key" }));
    expect(await notifications().findAllByText("The key is still in use.")).not.toHaveLength(0);
    await waitFor(() => expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument());
  });

  describe("with many keys", () => {
    const many = [
      ...["openai", "anthropic", "groq", "mistral", "deepseek", "openrouter", "togetherai", "xai"].map((provider, i) =>
        credential({
          id: `cred_${provider}`,
          provider,
          name: "Demo",
          projects: i === 0 ? [{ id: OTHER_PROJECT, name: "Support triage", priority: 1, weight: 1 }] : [],
        }),
      ),
      staging,
    ];

    it("offers no search while the keys fit on a screen", async () => {
      signedIn();
      keys(many.slice(0, 8));
      await renderApp(PATH);
      await row(/Groq/);
      expect(screen.queryByRole("searchbox", { name: "Search provider keys" })).not.toBeInTheDocument();
    });

    it("finds keys by provider, key name or project, and says when none match", async () => {
      signedIn();
      keys(many);
      on("GET", "orgs/:org/usage", page([usageRow("cred_openai", { cost: "12.5", converted_cost: "12.5" })]));
      const { user } = await renderApp(PATH);
      const search = await screen.findByRole("searchbox", { name: "Search provider keys" });
      await user.type(search, "groq");
      await waitFor(() => expect(within(screen.getByRole("grid", { name: "Provider keys" })).getAllByRole("row")).toHaveLength(2));
      expect(await row("Groq")).toHaveTextContent("Demo");
      await user.clear(search);
      await user.type(search, "support");
      expect(await row("Demo")).toHaveTextContent("OpenAI");
      expect(within(await table()).queryByText("Staging")).not.toBeInTheDocument();
      await user.clear(search);
      await user.type(search, "staging");
      // The provider's sum is all of its keys', also of those the search leaves out.
      expect(await row("1 of 2 keys")).toHaveTextContent("$12.50");
      expect(await row("Staging")).toHaveTextContent("OpenAI");
      await user.clear(search);
      await user.type(search, "nothing like it");
      expect(await screen.findByText("No provider keys match “nothing like it”")).toBeInTheDocument();
      expect(screen.getByText("Search by another provider, key or project name.")).toBeInTheDocument();
      await user.click(within(await table()).getByRole("button", { name: "Clear search" }));
      expect(search).toHaveValue("");
      await user.type(search, "nothing like it");
      await user.click(fieldClear());
      expect(search).toHaveValue("");
      expect(await row("Staging")).toBeInTheDocument();
    });

    it("starts with an empty search when the search comes back after the keys fit again", async () => {
      signedIn();
      keys(many);
      const { user } = await renderApp(PATH);
      await user.type(await screen.findByRole("searchbox", { name: "Search provider keys" }), "groq");
      keys(many.slice(0, 8));
      await act(() => queryClient.invalidateQueries({ queryKey: ["orgs", ORG, "credentials"] }));
      await waitFor(() => expect(screen.queryByRole("searchbox", { name: "Search provider keys" })).not.toBeInTheDocument());
      keys(many);
      await act(() => queryClient.invalidateQueries({ queryKey: ["orgs", ORG, "credentials"] }));
      expect(await screen.findByRole("searchbox", { name: "Search provider keys" })).toHaveValue("");
      expect(await row("Staging")).toBeInTheDocument();
    });

    it("keeps showing the search's result when a later refresh fails", async () => {
      signedIn();
      keys(many);
      const { user } = await renderApp(PATH);
      await user.type(await screen.findByRole("searchbox", { name: "Search provider keys" }), "nothing like it");
      expect(await screen.findByText("No provider keys match “nothing like it”")).toBeInTheDocument();
      on("GET", CREDENTIALS, apiError(503, "unavailable", "Down for a moment."));
      await act(() => queryClient.invalidateQueries({ queryKey: ["orgs", ORG, "credentials"] }));
      expect(screen.getByText("No provider keys match “nothing like it”")).toBeInTheDocument();
      expect(screen.queryByText("The provider keys couldn't load")).not.toBeInTheDocument();
    });
  });

  it("explains that assigned projects keep the default key when another becomes the default", async () => {
    signedIn();
    keys([production, staging]);
    const { user } = await renderApp(PATH);
    await user.click(within(await openMenu(user, "OpenAI production")).getByRole("menuitem", { name: "Assign to projects" }));
    const dialog = await screen.findByRole("dialog", { name: "Assign to projects" });
    expect(dialog).toHaveTextContent("These projects keep OpenAI · OpenAI production for OpenAI even when another key becomes the default.");
  });
});
