import { screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ALL_PROJECT_RIGHTS, exchangeRates, myMembership, signedIn } from "~/test/fixtures";
import type { PriceVersionView, ProjectPriceView } from "~/api/generated/types";
import { catalogueModel, modelsApi, projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on, requests } from "~/test/network";
import { renderApp } from "~/test/render";

const PRICES = "orgs/:org/projects/:project/prices";

function version(overrides: Partial<PriceVersionView> = {}): PriceVersionView {
  return {
    id: "price_01",
    provider: "anthropic",
    model_id: "claude-sonnet-4-5",
    starts_at: "2026-11-01T00:00:00Z",
    prices: { input_price: "2.40", output_price: "12" },
    percent: null,
    removed: false,
    note: "Contract 2027",
    catalogue: { input_price: "3", output_price: "15" },
    created_by: { kind: "user", id: "usr_owner" },
    created_at: "2026-11-01T00:00:00Z",
    ...overrides,
  };
}

function priced(overrides: Partial<ProjectPriceView> = {}): ProjectPriceView {
  return {
    provider: "anthropic",
    model_id: "claude-sonnet-4-5",
    catalogue_model_id: "cm_sonnet",
    current: version(),
    scheduled: [],
    catalogue: { input_price: "3", output_price: "15", cache_read_price: "0.3" },
    effective: { input_price: "2.40", output_price: "12", cache_read_price: "0.3" },
    source: "project",
    catalogue_changed: false,
    ...overrides,
  };
}

function setUp({ rights, list = [priced()] }: { rights?: readonly string[]; list?: ProjectPriceView[] } = {}) {
  signedIn(rights ? { projectRights: rights } : {});
  projectData({ models: [catalogueModel()] });
  modelsApi({ models: [catalogueModel(), catalogueModel({ id: "cm_haiku", model_id: "claude-haiku-4-5" })] });
  on("GET", PRICES, { data: list, has_more: false, next_cursor: null });
  on("GET", `${PRICES}/history`, { data: list.flatMap((r) => [...r.scheduled, ...(r.current ? [r.current] : [])]), has_more: false, next_cursor: null });
}

describe("PricesTab", () => {
  it("lists the project's prices by provider with what each sets, its note and when it holds", async () => {
    setUp({
      list: [
        priced({ catalogue_changed: true, scheduled: [version({ id: "price_02", starts_at: "2027-01-01T00:00:00Z", prices: null, percent: "80" })] }),
        priced({
          model_id: null,
          catalogue_model_id: null,
          current: version({ model_id: null, prices: null, percent: "90", note: "" }),
          effective: null,
          catalogue: null,
        }),
      ],
    });
    await renderApp(projectPath("models?tab=prices"));

    const row = await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ });
    expect(row).toHaveTextContent("$2.40 / $12.00 · Contract 2027");
    expect(within(row).getByText("KPMR changed")).toBeInTheDocument();
    expect(within(row).getByText(/^Scheduled from .*2027/)).toBeInTheDocument();
    expect(screen.getByRole("gridcell", { name: /Every model of Anthropic/ })).toHaveTextContent("90 % of KPMR");
    expect(screen.getByText("Requests cost the project's price, else KPMR's.")).toBeInTheDocument();
  });

  it("sets a price with a note, and shows what the gateway refuses on its field", async () => {
    setUp({ list: [] });
    let sent: unknown = null;
    let calls = 0;
    on("POST", PRICES, ({ body }: { body: unknown }) => {
      sent = body;
      calls += 1;
      return calls === 1 ? apiError(400, "invalid_request", "A note is up to 200 characters on one line.", { param: "note" }) : version();
    });
    const { user } = await renderApp(projectPath("models?tab=prices"));

    await user.click(await screen.findByRole("button", { name: "Set price" }));
    const dialog = await screen.findByRole("dialog", { name: "Set the project's price" });
    await user.click(within(dialog).getByRole("combobox", { name: "Model" }));
    await user.click(await screen.findByRole("option", { name: "claude-haiku-4-5" }));
    await user.type(within(dialog).getByRole("spinbutton", { name: /Input price/ }), "0.80");
    await user.type(within(dialog).getByRole("textbox", { name: "Note" }), "Contract 2027");
    await user.click(within(dialog).getByRole("button", { name: "Save price" }));
    expect(await within(dialog).findByText("A note is up to 200 characters on one line.")).toBeInTheDocument();

    await user.click(within(dialog).getByRole("button", { name: "Save price" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Set the project's price" })).not.toBeInTheDocument());
    expect(sent).toEqual({
      provider: "anthropic",
      model_id: "claude-haiku-4-5",
      prices: { input_price: "0.80", currency: "USD" },
      note: "Contract 2027",
    });
  });

  it("asks for a percentage when the price is for every model of a provider", async () => {
    setUp({ list: [] });
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Set price" }));
    const dialog = await screen.findByRole("dialog", { name: "Set the project's price" });
    expect(within(dialog).queryByRole("spinbutton", { name: /Input price/ })).not.toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Save price" })).toHaveAttribute("aria-disabled", "true");
  });

  it("takes prices in any currency with a rate", async () => {
    setUp({ list: [] });
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Set price" }));
    const dialog = await screen.findByRole("dialog", { name: "Set the project's price" });
    await user.click(within(dialog).getByRole("combobox", { name: "Model" }));
    await user.click(await screen.findByRole("option", { name: "claude-haiku-4-5" }));
    expect(within(dialog).getByRole("combobox", { name: "Currency" })).toHaveTextContent("USD");
  });

  it("takes only dollars on an install without exchange rates", async () => {
    setUp({ list: [] });
    on("GET", "me/exchange-rates", exchangeRates({}, true));
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Set price" }));
    const dialog = await screen.findByRole("dialog", { name: "Set the project's price" });
    await user.click(within(dialog).getByRole("combobox", { name: "Model" }));
    await user.click(await screen.findByRole("option", { name: "claude-haiku-4-5" }));
    expect(within(dialog).getByRole("spinbutton", { name: /Input price/ })).toBeInTheDocument();
    expect(within(dialog).queryByRole("combobox", { name: "Currency" })).not.toBeInTheDocument();
  });

  it("shows prices without the ways to change them to someone without the right", async () => {
    setUp({ rights: ALL_PROJECT_RIGHTS.filter((r) => r !== "prices.manage") });
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ }));
    const sheet = await screen.findByRole("dialog", { name: "claude-sonnet-4-5" });
    expect(await within(sheet).findByText("Prices now")).toBeInTheDocument();
    expect(within(sheet).getByText("KPMR $3.00")).toBeInTheDocument();
    expect(within(sheet).queryByRole("button", { name: "Change price" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Set price" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Import CSV" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Export CSV" })).toBeEnabled();
  });

  it("removes a price from the start of a later day", async () => {
    setUp();
    on("POST", PRICES, version({ removed: true, prices: null }));
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ }));
    const sheet = await screen.findByRole("dialog", { name: "claude-sonnet-4-5" });
    await user.click(await within(sheet).findByRole("button", { name: "Remove price" }));
    const dialog = await screen.findByRole("dialog", { name: "Remove the project's price?" });
    await user.click(within(dialog).getByRole("combobox", { name: "Starts" }));
    await user.click(await screen.findByRole("option", { name: "At the start of a day" }));
    expect(within(dialog).getByRole("button", { name: "Remove price" })).toHaveAttribute("aria-disabled", "true");
    await user.click(within(dialog).getByRole("button", { name: /^Day/ }));
    const calendar = await screen.findByRole("dialog", { name: /date/i });
    const enabled = () =>
      within(calendar)
        .queryAllByRole("button")
        .filter((b) => /, \d{4}$/.test(b.getAttribute("aria-label") ?? "") && !b.hasAttribute("disabled"));
    if (enabled().length === 0) await user.click(within(calendar).getByRole("button", { name: /next month/i }));
    await user.click(enabled()[0] as HTMLElement);
    await user.click(within(dialog).getByRole("button", { name: "Remove price" }));
    await waitFor(() => expect(requests("POST", PRICES)).toHaveLength(1));
    const body = requests("POST", PRICES)[0]?.body as { starts_at: string };
    expect(body).toEqual({ provider: "anthropic", model_id: "claude-sonnet-4-5", removed: true, starts_at: expect.any(String) });
    expect(Date.parse(body.starts_at)).toBeGreaterThan(Date.now());
    expect(new Date(body.starts_at).getUTCMinutes()).toBe(0);
  });

  it("fills the dialog from the price of the model picked, in dollars when the price names no currency", async () => {
    setUp({
      list: [
        priced({
          current: version({ prices: { input_price: "2.40", output_price: "12" }, note: "" }),
          catalogue: { input_price: "3", output_price: "15", cache_read_price: "0.3" },
        }),
      ],
    });
    signedIn({ memberships: [myMembership({ org_currency: "EUR" })] });
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Set price" }));
    const dialog = await screen.findByRole("dialog", { name: "Set the project's price" });
    await user.click(within(dialog).getByRole("combobox", { name: "Model" }));
    await user.click(await screen.findByRole("option", { name: "claude-sonnet-4-5" }));
    expect(await screen.findByRole("dialog", { name: "Change the project's price" })).toBeInTheDocument();
    expect(within(dialog).getByRole("spinbutton", { name: /Input price/ })).toHaveValue("2.40");
    expect(within(dialog).getByRole("combobox", { name: "Currency" })).toHaveTextContent("USD");
    // KPMR's price, not the project's, beside a price left empty.
    expect(within(dialog).getByRole("spinbutton", { name: /Cache read price/ })).toHaveAttribute("placeholder", expect.stringMatching(/^KPMR: €0\.2/));

    await user.click(within(dialog).getByRole("combobox", { name: "Model" }));
    await user.click(await screen.findByRole("option", { name: "claude-haiku-4-5" }));
    expect(await screen.findByRole("dialog", { name: "Set the project's price" })).toBeInTheDocument();
    expect(within(dialog).getByRole("spinbutton", { name: /Input price/ })).toHaveValue("");
  });

  it("fills the dialog a link opens from the price in force, also when the list comes after", async () => {
    setUp();
    const held: ((v: unknown) => void)[] = [];
    on("GET", PRICES, () => new Promise((r) => held.push(r)));
    await renderApp(projectPath("models?tab=prices&set=anthropic/claude-sonnet-4-5"));
    await waitFor(() => expect(held).toHaveLength(1));
    expect(screen.queryByRole("dialog", { name: /project's price/ })).not.toBeInTheDocument();
    held.splice(0).forEach((r) => r({ data: [priced()], has_more: false, next_cursor: null }));
    const dialog = await screen.findByRole("dialog", { name: "Change the project's price" });
    expect(within(dialog).getByRole("spinbutton", { name: /Input price/ })).toHaveValue("2.40");
  });

  it("cancels a scheduled price before it starts", async () => {
    setUp({ list: [priced({ scheduled: [version({ id: "price_02", starts_at: "2027-01-01T00:00:00Z", prices: null, percent: "80" })] })] });
    on("DELETE", `${PRICES}/:price`, { cancelled: true });
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ }));
    const sheet = await screen.findByRole("dialog", { name: "claude-sonnet-4-5" });
    await user.click(await within(sheet).findByRole("button", { name: "Actions for this version" }));
    await user.click(await screen.findByRole("menuitem", { name: "Cancel scheduled price" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Cancel this scheduled price?" });
    await user.click(within(dialog).getByRole("button", { name: "Cancel scheduled price" }));
    await waitFor(() => expect(requests("DELETE", `${PRICES}/:price`).map((r) => r.path)).toEqual([expect.stringMatching(/\/prices\/price_02$/)]));
  });

  it("imports a price list and names the line the gateway refused", async () => {
    setUp({ list: [] });
    on(
      "POST",
      `${PRICES}/batch`,
      apiError(400, "invalid_request", "`gpt-9` isn't in the project's catalogue; add the model first.", { param: "prices[1].model_id" }),
    );
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Import CSV" }));
    const dialog = await screen.findByRole("dialog", { name: "Import prices" });
    const picker = dialog.querySelector('input[type="file"]') as HTMLInputElement;
    await user.upload(picker, new File(["provider,model_id,percent\nanthropic,claude-sonnet-4-5,80\nopenai,gpt-9,80\n"], "prices.csv", { type: "text/csv" }));
    expect(await within(dialog).findByText("2 prices to import.")).toBeInTheDocument();
    await user.click(within(dialog).getByRole("button", { name: "Import" }));
    expect(await within(dialog).findByText("Line 3: `gpt-9` isn't in the project's catalogue; add the model first.")).toBeInTheDocument();
    expect(requests("POST", `${PRICES}/batch`).at(-1)?.body).toEqual({
      prices: [
        { provider: "anthropic", model_id: "claude-sonnet-4-5", percent: "80" },
        { provider: "openai", model_id: "gpt-9", percent: "80" },
      ],
    });
  });
});
