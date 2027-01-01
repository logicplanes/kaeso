import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ALL_PROJECT_RIGHTS, exchangeRates, myMembership, signedIn } from "~/test/fixtures";
import type { PriceVersionView, ProjectPriceView } from "~/api/generated/types";
import { catalogueModel, modelsApi, projectData, projectPath } from "~/test/fixtures/project";
import { apiError, on, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";
import { hoverReason } from "~/test/fixtures/org";
import { moneyIn } from "~/format/currency";
import { pricesIn } from "~/format/prices";
import { versionSummary } from "./prices-tab";

const PRICES = "orgs/:org/projects/:project/prices";

const saved = vi.hoisted(() => vi.fn());
vi.mock("~/features/project/playground/export", async (original) => ({
  ...(await original<typeof import("~/features/project/playground/export")>()),
  saveText: saved,
}));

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
    expect(screen.getByRole("gridcell", { name: /Every model of Anthropic/ })).toHaveTextContent("90% of KPMR");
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
    const dialog = await screen.findByRole("dialog", { name: "Set price" });
    await user.click(within(dialog).getByRole("combobox", { name: "Model" }));
    await user.click(await screen.findByRole("option", { name: "claude-haiku-4-5" }));
    await user.type(within(dialog).getByRole("spinbutton", { name: /Input price/ }), "0.80");
    await user.type(within(dialog).getByRole("textbox", { name: /^Note/ }), "Contract 2027");
    await user.click(within(dialog).getByRole("button", { name: "Save price" }));
    expect(await within(dialog).findByText("A note is up to 200 characters on one line.")).toBeInTheDocument();

    await user.click(within(dialog).getByRole("button", { name: "Save price" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Set price" })).not.toBeInTheDocument());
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
    const dialog = await screen.findByRole("dialog", { name: "Set price" });
    expect(within(dialog).queryByRole("spinbutton", { name: /Input price/ })).not.toBeInTheDocument();
    expect(within(dialog).getByRole("button", { name: "Save price" })).toHaveAttribute("aria-disabled", "true");
  });

  it("takes prices in any currency with a rate", async () => {
    setUp({ list: [] });
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Set price" }));
    const dialog = await screen.findByRole("dialog", { name: "Set price" });
    await user.click(within(dialog).getByRole("combobox", { name: "Model" }));
    await user.click(await screen.findByRole("option", { name: "claude-haiku-4-5" }));
    expect(within(dialog).getByRole("combobox", { name: "Currency" })).toHaveTextContent("USD");
  });

  it("takes only dollars on an install without exchange rates", async () => {
    setUp({ list: [] });
    on("GET", "me/exchange-rates", exchangeRates({}, true));
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Set price" }));
    const dialog = await screen.findByRole("dialog", { name: "Set price" });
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
    const dialog = await screen.findByRole("dialog", { name: "Remove price?" });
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
    const dialog = await screen.findByRole("dialog", { name: "Set price" });
    await user.click(within(dialog).getByRole("combobox", { name: "Model" }));
    await user.click(await screen.findByRole("option", { name: "claude-sonnet-4-5" }));
    expect(await screen.findByRole("dialog", { name: "Change price" })).toBeInTheDocument();
    expect(within(dialog).getByRole("spinbutton", { name: /Input price/ })).toHaveValue("2.40");
    expect(within(dialog).getByRole("combobox", { name: "Currency" })).toHaveTextContent("USD");
    // KPMR's price, not the project's, beside a price left empty.
    expect(within(dialog).getByRole("spinbutton", { name: /Cache read price/ })).toHaveAttribute("placeholder", expect.stringMatching(/^KPMR: €0\.2/));
    const field = within(dialog).getByRole("spinbutton", { name: /Cache read price/ }).parentElement;
    expect(field, "one currency at a time").not.toHaveTextContent("$");
    await user.type(within(dialog).getByRole("spinbutton", { name: /Cache read price/ }), "0,2");
    expect(field).toHaveTextContent("$");
    expect(within(dialog).getByRole("spinbutton", { name: /Cache read price/ })).toHaveFocus();

    await user.click(within(dialog).getByRole("combobox", { name: "Model" }));
    await user.click(await screen.findByRole("option", { name: "claude-haiku-4-5" }));
    expect(await screen.findByRole("dialog", { name: "Set price" })).toBeInTheDocument();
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
    const dialog = await screen.findByRole("dialog", { name: "Change price" });
    expect(within(dialog).getByRole("spinbutton", { name: /Input price/ })).toHaveValue("2.40");
  });

  it("cancels a scheduled price before it starts", async () => {
    const tomorrow = new Date(Date.now() + 86_400_000).toISOString();
    setUp({ list: [priced({ scheduled: [version({ id: "price_02", starts_at: tomorrow, prices: null, percent: "80" })] })] });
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

  afterEach(() => vi.unstubAllGlobals());

  it("exports the prices in force and scheduled as a CSV file", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ });
    await user.click(screen.getByRole("button", { name: "Export CSV" }));
    expect(saved).toHaveBeenCalledTimes(1);
    const [name, text, type] = saved.mock.calls[0] as [string, string, string];
    expect([name, type]).toEqual([expect.stringMatching(/^model-prices-.+\.csv$/), "text/csv"]);
    expect(text).toContain("anthropic,claude-sonnet-4-5,2026-11-01T00:00:00Z,,,2.40,12,");
  });

  it("opens a price's sheet, changes it from there, and closes both", async () => {
    setUp({ list: [priced({ catalogue_changed: true })] });
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ }));
    const sheet = await screen.findByRole("dialog", { name: "claude-sonnet-4-5" });
    expect(within(sheet).getByText("KPMR's price changed since this price was set; the project's price holds.")).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Change price" }));
    const dialog = await screen.findByRole("dialog", { name: "Change price" });
    expect(within(dialog).getByRole("spinbutton", { name: /Input price/ })).toHaveValue("2.40");
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Change price" })).not.toBeInTheDocument());
    await user.click(within(await screen.findByRole("dialog", { name: "claude-sonnet-4-5" })).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "claude-sonnet-4-5" })).not.toBeInTheDocument());
  });

  it("names a provider's percentage in its sheet and says when its history can't load", async () => {
    setUp({
      list: [
        priced({
          model_id: null,
          catalogue_model_id: null,
          current: version({ model_id: null, prices: null, percent: "90" }),
          effective: null,
          catalogue: null,
        }),
      ],
    });
    on("GET", `${PRICES}/history`, apiError(500, "server_error", "The gateway hit an error."));
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("gridcell", { name: /Every model of Anthropic/ }));
    const sheet = await screen.findByRole("dialog", { name: "Every model of Anthropic" });
    expect(await within(sheet).findByText("The history couldn't load")).toBeInTheDocument();
    expect(within(sheet).queryByText("Prices now")).not.toBeInTheDocument();
  });

  it("sets a provider's percentage from the keyboard", async () => {
    setUp({ list: [] });
    on("POST", PRICES, version({ model_id: null, prices: null, percent: "90" }));
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Set price" }));
    const dialog = await screen.findByRole("dialog", { name: "Set price" });
    expect(within(dialog).getByText(/For the prices of the provider's models that have no percentage/)).toBeInTheDocument();
    await user.type(within(dialog).getByRole("spinbutton", { name: "Percentage of KPMR's price" }), "90{Enter}");
    await waitFor(() => expect(requests("POST", PRICES).map((r) => r.body)).toEqual([{ provider: "anthropic", percent: "90" }]));
  });

  it("schedules a model's prices in another currency, with the prices beyond input and output", async () => {
    setUp({ list: [] });
    on("POST", PRICES, version({ starts_at: "2099-01-01T00:00:00Z" }));
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Set price" }));
    const dialog = await screen.findByRole("dialog", { name: "Set price" });
    await user.click(within(dialog).getByRole("combobox", { name: "Model" }));
    await user.click(await screen.findByRole("option", { name: "claude-haiku-4-5" }));
    await user.click(within(dialog).getByRole("combobox", { name: "Currency" }));
    await user.click(await screen.findByRole("option", { name: /^EUR/ }));
    await user.click(within(dialog).getByRole("button", { name: "Reasoning, image and audio prices" }));
    await user.type(within(dialog).getByRole("spinbutton", { name: /Reasoning price/ }), "9");
    expect(within(dialog).getByRole("spinbutton", { name: /Audio output price/ })).toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Starts" }));
    await user.click(await screen.findByRole("option", { name: "At the start of a day" }));
    await user.click(within(dialog).getByRole("button", { name: /^Day/ }));
    const calendar = await screen.findByRole("dialog", { name: /date/i });
    const enabled = () =>
      within(calendar)
        .queryAllByRole("button")
        .filter((b) => /, \d{4}$/.test(b.getAttribute("aria-label") ?? "") && !b.hasAttribute("disabled"));
    if (enabled().length === 0) await user.click(within(calendar).getByRole("button", { name: /next month/i }));
    await user.click(enabled()[0] as HTMLElement);
    await user.click(within(dialog).getByRole("button", { name: "Schedule price" }));
    expect(await screen.findByText("Price scheduled")).toBeInTheDocument();
    const body = requests("POST", PRICES)[0]?.body as { prices: Record<string, string>; starts_at: string };
    expect(body.prices).toEqual({ reasoning_price: "9", currency: "EUR" });
    expect(Date.parse(body.starts_at)).toBeGreaterThan(Date.now());
  });

  it("shows an error the gateway gives no field for, and switches to another provider's models", async () => {
    setUp({ list: [] });
    modelsApi({
      models: [catalogueModel(), catalogueModel({ id: "cm_gpt", provider: "openai", model_id: "gpt-4o" })],
    });
    on("POST", PRICES, apiError(409, "conflict", "Another price starts at the same time."));
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Set price" }));
    const dialog = await screen.findByRole("dialog", { name: "Set price" });
    await user.click(within(dialog).getByRole("combobox", { name: "Provider" }));
    await user.click(await screen.findByRole("option", { name: "OpenAI" }));
    await user.click(within(dialog).getByRole("combobox", { name: "Model" }));
    expect(await screen.findByRole("option", { name: "gpt-4o" })).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: "claude-haiku-4-5" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: "gpt-4o" }));
    await user.type(within(dialog).getByRole("spinbutton", { name: /Input price/ }), "1");
    await user.click(within(dialog).getByRole("button", { name: "Save price" }));
    expect(await within(dialog).findByText("Another price starts at the same time.")).toBeInTheDocument();
  });

  it("removes a price from the keyboard, waits for a day when asked for one, and shows what the gateway refuses", async () => {
    setUp();
    on("POST", PRICES, apiError(409, "conflict", "This price was changed meanwhile."));
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ }));
    const sheet = await screen.findByRole("dialog", { name: "claude-sonnet-4-5" });
    await user.click(await within(sheet).findByRole("button", { name: "Remove price" }));
    let dialog = await screen.findByRole("dialog", { name: "Remove price?" });
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Remove price?" })).not.toBeInTheDocument());
    await user.click(await within(sheet).findByRole("button", { name: "Remove price" }));
    dialog = await screen.findByRole("dialog", { name: "Remove price?" });
    await user.click(within(dialog).getByRole("combobox", { name: "Starts" }));
    await user.click(await screen.findByRole("option", { name: "At the start of a day" }));
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(requests("POST", PRICES)).toHaveLength(0);
    await user.click(within(dialog).getByRole("combobox", { name: "Starts" }));
    await user.click(await screen.findByRole("option", { name: "Now" }));
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(await within(dialog).findByText("This price was changed meanwhile.")).toBeInTheDocument();
  });

  it("imports nothing from a file with a bad line, and names the gateway's refusal without a line", async () => {
    setUp({ list: [] });
    on("POST", `${PRICES}/batch`, apiError(503, "unavailable", "Prices can't change right now."));
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Import CSV" }));
    let dialog = await screen.findByRole("dialog", { name: "Import prices" });
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Import prices" })).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "Import CSV" }));
    dialog = await screen.findByRole("dialog", { name: "Import prices" });
    const picker = dialog.querySelector('input[type="file"]') as HTMLInputElement;
    const clicked = vi.spyOn(picker, "click");
    await user.click(within(dialog).getByRole("button", { name: "Choose file" }));
    expect(clicked).toHaveBeenCalled();
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(requests("POST", `${PRICES}/batch`)).toHaveLength(0);
    await user.upload(picker, new File(["provider,model_id,percent\nanthropic,claude-sonnet-4-5,eighty\n"], "bad.csv", { type: "text/csv" }));
    expect((await within(dialog).findByText("percent")).parentElement).toHaveTextContent("Line 2: percent is eighty; write a number such as 80.");
    expect(within(dialog).getByText("bad.csv")).toBeInTheDocument();
    await user.upload(picker, new File(["provider,model_id,percent\nanthropic,claude-sonnet-4-5,80\n"], "good.csv", { type: "text/csv" }));
    expect(await within(dialog).findByText("1 price to import.")).toBeInTheDocument();
    await user.keyboard("{Meta>}{Enter}{/Meta}");
    expect(await within(dialog).findByText("Prices can't change right now.")).toBeInTheDocument();
  });

  it("says how many lines of a file repeat a price the project has", async () => {
    setUp();
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Import CSV" }));
    const dialog = await screen.findByRole("dialog", { name: "Import prices" });
    const picker = dialog.querySelector('input[type="file"]') as HTMLInputElement;
    const text =
      "provider,model_id,starts_at,input_price,output_price,note\nanthropic,claude-sonnet-4-5,2026-11-01T00:00:00Z,2.40,12,Contract 2027\nanthropic,claude-haiku-4-5,,1,,\n";
    await user.upload(picker, new File([text], "prices.csv", { type: "text/csv" }));
    expect(await within(dialog).findByText("1 price to import. 1 line repeats a price the project has and stays as it is.")).toBeInTheDocument();
  });

  it("on a phone, sets a price with the button beside the title and keeps the CSV behind the menu", async () => {
    asPhone();
    setUp();
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ });
    await user.click(screen.getByRole("button", { name: "Set price" }));
    const dialog = await screen.findByRole("dialog", { name: "Set price" });
    await user.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    await user.click(screen.getByRole("button", { name: "More actions" }));
    expect(await screen.findByRole("menuitem", { name: "Export CSV" })).toBeInTheDocument();
    await user.click(screen.getByRole("menuitem", { name: "Import CSV" }));
    expect(await screen.findByRole("dialog", { name: /Import/ })).toBeInTheDocument();
  });

  it("on a phone, offers no price to set without the right", async () => {
    asPhone();
    setUp({ rights: ALL_PROJECT_RIGHTS.filter((r) => r !== "prices.manage") });
    await renderApp(projectPath("models?tab=prices"));
    await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ });
    expect(screen.queryByRole("button", { name: "Set price" })).toBeNull();
  });

  it("on a phone, says a price is scheduled without its date and leaves the price column out", async () => {
    asPhone();
    setUp({ list: [priced({ scheduled: [version({ id: "price_02", starts_at: "2099-01-01T00:00:00Z" })] })] });
    await renderApp(projectPath("models?tab=prices"));
    const row = await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ });
    expect(within(row).getByText("Scheduled")).toBeInTheDocument();
    // The subtitle says what the version sets; the price column ("$2.40 / $12") is left out.
    expect(row.textContent).toContain("$2.40 / $12.00 · Contract 2027");
    expect(row.textContent).not.toMatch(/\$2\.40 \/ \$12(?!\.)/);
  });
});

describe("PricesTab, more", () => {
  it("sorts a provider's models, puts its percentage first and shows a model priced only from later", async () => {
    setUp({
      list: [
        priced(),
        priced({
          model_id: null,
          catalogue_model_id: null,
          current: version({ model_id: null, prices: null, percent: "90", note: "" }),
          effective: null,
          catalogue: null,
        }),
        priced({
          model_id: "claude-haiku-4-5",
          catalogue_model_id: "cm_haiku",
          current: null,
          scheduled: [version({ id: "price_03", model_id: "claude-haiku-4-5", starts_at: "2099-01-01T00:00:00Z", prices: null, percent: "70", note: "" })],
        }),
      ],
    });
    await renderApp(projectPath("models?tab=prices"));
    await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ });
    const cells = screen.getAllByRole("gridcell").map((c) => c.textContent ?? "");
    const at = (text: string) => cells.findIndex((c) => c.includes(text));
    expect(at("Every model of Anthropic")).toBeLessThan(at("claude-haiku-4-5"));
    expect(at("claude-haiku-4-5")).toBeLessThan(at("claude-sonnet-4-5"));
    expect(cells[at("claude-haiku-4-5")]).toContain("70% of KPMR");
    expect(cells[at("claude-haiku-4-5")]).toMatch(/From 1 Jan 2099/);
  });

  it("says the prices couldn't load", async () => {
    setUp();
    on("GET", PRICES, apiError(500, "server_error", "The gateway hit an error."));
    await renderApp(projectPath("models?tab=prices"));
    expect(await screen.findByText("The prices couldn't load")).toBeInTheDocument();
  });

  it("opens a provider's percentage from a link, filled in", async () => {
    setUp({
      list: [
        priced({
          model_id: null,
          catalogue_model_id: null,
          current: version({ model_id: null, prices: null, percent: "90", note: "" }),
          effective: null,
          catalogue: null,
        }),
      ],
    });
    await renderApp(projectPath("models?tab=prices&set=anthropic/"));
    const dialog = await screen.findByRole("dialog", { name: "Change price" });
    expect(within(dialog).getByRole("combobox", { name: "Model" })).toHaveTextContent("Every model");
    expect(within(dialog).getByRole("spinbutton", { name: "Percentage of KPMR's price" })).toHaveValue("90");
  });

  it("opens a provider's percentage from a link without the slash too", async () => {
    setUp({
      list: [
        priced({
          model_id: null,
          catalogue_model_id: null,
          current: version({ model_id: null, prices: null, percent: "90", note: "" }),
          effective: null,
          catalogue: null,
        }),
      ],
    });
    await renderApp(projectPath("models?tab=prices&set=anthropic"));
    const dialog = await screen.findByRole("dialog", { name: "Change price" });
    expect(within(dialog).getByRole("combobox", { name: "Model" })).toHaveTextContent("Every model");
    expect(within(dialog).getByRole("spinbutton", { name: "Percentage of KPMR's price" })).toHaveValue("90");
  });

  it("keeps the long-prompt prices set through the API, in their currency", async () => {
    const tiers = [{ above: 200000, input_price: "6", output_price: "22.5" }];
    setUp({ list: [priced({ current: version({ prices: { input_price: "2.40", output_price: "12", currency: "EUR", price_tiers: tiers } as never }) })] });
    on("POST", PRICES, version());
    const { user } = await renderApp(projectPath("models?tab=prices&set=anthropic/claude-sonnet-4-5"));
    const dialog = await screen.findByRole("dialog", { name: "Change price" });
    expect(within(dialog).getByText("The long-prompt and other unit prices set through the API stay with the new price, in its currency.")).toBeInTheDocument();
    expect(within(dialog).getByRole("combobox", { name: "Currency" })).toHaveTextContent("EUR");
    expect(within(dialog).getByRole("combobox", { name: "Currency" })).toBeDisabled();
    const input = within(dialog).getByRole("spinbutton", { name: /Input price/ });
    await user.clear(input);
    await user.type(input, "2.20");
    await user.click(within(dialog).getByRole("button", { name: "Save price" }));
    expect(await screen.findByText("Price saved")).toBeInTheDocument();
    expect((requests("POST", PRICES)[0]?.body as { prices: unknown }).prices).toEqual({
      input_price: "2.20",
      output_price: "12",
      price_tiers: tiers,
      currency: "EUR",
    });
  });

  it("changes the price per web search and keeps every other unit price, and says what it costs in the list and the sheet", async () => {
    const image = { per: "image", of: "output", usd: "0.04" };
    const search = { per: "search", of: "input", usd: "0.01" };
    setUp({
      list: [
        priced({
          current: version({ prices: { input_price: "2.40", output_price: "12", unit_prices: [search, image] } }),
          catalogue: { input_price: "3", output_price: "15", unit_prices: [{ ...search, usd: "0.012" }] },
          effective: { input_price: "2.40", output_price: "12", unit_prices: [search, image] },
        }),
      ],
    });
    on("POST", PRICES, version());
    const { user } = await renderApp(projectPath("models?tab=prices"));
    const row = await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ });
    expect(row).toHaveTextContent("$2.40 / $12.00 · $0.01 per web search · 1 unit price");
    await user.click(row);
    const sheet = await screen.findByRole("dialog", { name: "claude-sonnet-4-5" });
    expect(sheet).toHaveTextContent("Price per web search$0.01KPMR $0.012");
    await user.click(within(sheet).getByRole("button", { name: "Change price" }));
    const dialog = await screen.findByRole("dialog", { name: "Change price" });
    const field = within(dialog).getByRole("spinbutton", { name: "Price per web search" });
    expect(field).toHaveValue("0.01");
    await user.clear(field);
    await user.type(field, "0.008");
    await user.click(within(dialog).getByRole("button", { name: "Save price" }));
    expect(await screen.findByText("Price saved")).toBeInTheDocument();
    expect((requests("POST", PRICES)[0]?.body as { prices: unknown }).prices).toEqual({
      input_price: "2.40",
      output_price: "12",
      unit_prices: [image, { ...search, usd: "0.008" }],
      currency: "USD",
    });
  });

  it("takes a price per web search alone, beside KPMR's as the placeholder, in any currency, and names what the gateway refuses on it", async () => {
    const search = { per: "search", of: "input", usd: "0.01" };
    setUp({ list: [] });
    modelsApi({ models: [catalogueModel({ effective: { ...catalogueModel().effective, unit_prices: [search] } })] });
    on("POST", PRICES, apiError(400, "invalid_request", "Something is off.", { param: "unit_prices" }));
    const { user } = await renderApp(projectPath("models?tab=prices&set=anthropic/claude-sonnet-4-5"));
    const dialog = await screen.findByRole("dialog", { name: "Set price" });
    const field = within(dialog).getByRole("spinbutton", { name: "Price per web search" });
    expect(field).toHaveAttribute("placeholder", "KPMR: $0.01");
    expect(within(dialog).queryByText(/KPMR's long-prompt and other unit prices/)).not.toBeInTheDocument();
    await user.type(field, "0.02");
    await user.click(within(dialog).getByRole("combobox", { name: "Currency" }));
    await user.click(await screen.findByRole("option", { name: /^EUR/ }));
    await user.click(within(dialog).getByRole("button", { name: "Save price" }));
    expect(await within(dialog).findByText("Something is off.")).toBeInTheDocument();
    expect(field).toHaveAccessibleDescription(/Something is off\./);
    expect(requests("POST", PRICES).map((r) => r.body)).toEqual([
      { provider: "anthropic", model_id: "claude-sonnet-4-5", prices: { unit_prices: [{ ...search, usd: "0.02" }], currency: "EUR" } },
    ]);
  });

  it("drops the price per web search once it is emptied", async () => {
    setUp({ list: [priced({ current: version({ prices: { input_price: "2.40", unit_prices: [{ per: "search", of: "input", usd: "0.01" }] } }) })] });
    on("POST", PRICES, version());
    const { user } = await renderApp(projectPath("models?tab=prices&set=anthropic/claude-sonnet-4-5"));
    const dialog = await screen.findByRole("dialog", { name: "Change price" });
    await user.clear(within(dialog).getByRole("spinbutton", { name: "Price per web search" }));
    await user.click(within(dialog).getByRole("button", { name: "Save price" }));
    await waitFor(() => expect(requests("POST", PRICES)).toHaveLength(1));
    expect((requests("POST", PRICES)[0]?.body as { prices: unknown }).prices).toEqual({ input_price: "2.40", currency: "USD" });
  });

  it("asks for no price per web search of a model that only makes images", async () => {
    setUp({ list: [] });
    modelsApi({ models: [catalogueModel({ effective: { ...catalogueModel().effective, output_modalities: ["image"] } })] });
    await renderApp(projectPath("models?tab=prices&set=anthropic/claude-sonnet-4-5"));
    const dialog = await screen.findByRole("dialog", { name: "Set price" });
    expect(within(dialog).getByRole("spinbutton", { name: /Input price/ })).toBeInTheDocument();
    expect(within(dialog).queryByRole("spinbutton", { name: "Price per web search" })).not.toBeInTheDocument();
  });

  it("imports a file, and ignores a picker closed without one", async () => {
    setUp({ list: [] });
    on("POST", `${PRICES}/batch`, { data: [version()] });
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Import CSV" }));
    const dialog = await screen.findByRole("dialog", { name: "Import prices" });
    const picker = dialog.querySelector('input[type="file"]') as HTMLInputElement;
    fireEvent.change(picker, { target: { files: [] } });
    expect(within(dialog).getByRole("button", { name: "Import" })).toHaveAttribute("aria-disabled", "true");
    await user.upload(picker, new File(["provider,model_id,percent\nanthropic,claude-sonnet-4-5,80\n"], "prices.csv", { type: "text/csv" }));
    await user.click(await within(dialog).findByRole("button", { name: "Import" }));
    expect(await screen.findByText("1 price imported")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Import prices" })).not.toBeInTheDocument());
  });
});

describe("PricesTab, edges", () => {
  const provider = () =>
    priced({
      model_id: null,
      catalogue_model_id: null,
      current: version({ model_id: null, prices: null, percent: "90", note: "" }),
      effective: null,
      catalogue: null,
    });

  it("asks for a provider when the project has no models", async () => {
    setUp({ list: [] });
    modelsApi({ models: [] });
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Set price" }));
    const dialog = await screen.findByRole("dialog", { name: "Set price" });
    expect(within(dialog).getByRole("button", { name: "Save price" })).toHaveAttribute("aria-disabled", "true");
    await hoverReason(user, within(dialog).getByRole("button", { name: "Save price" }), "Choose a model or a provider first.");
  });

  it("changes and removes a provider's percentage from its sheet", async () => {
    setUp({ list: [provider()] });
    on("POST", PRICES, version({ model_id: null, removed: true, prices: null }));
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("gridcell", { name: /Every model of Anthropic/ }));
    const sheet = await screen.findByRole("dialog", { name: "Every model of Anthropic" });
    await user.click(within(sheet).getByRole("button", { name: "Change price" }));
    const dialog = await screen.findByRole("dialog", { name: "Change price" });
    expect(within(dialog).getByRole("spinbutton", { name: "Percentage of KPMR's price" })).toHaveValue("90");
    await user.keyboard("{Escape}");
    await user.click(within(await screen.findByRole("dialog", { name: "Every model of Anthropic" })).getByRole("button", { name: "Remove price" }));
    const remove = await screen.findByRole("dialog", { name: "Remove price?" });
    await user.click(within(remove).getByRole("button", { name: "Remove price" }));
    await waitFor(() => expect(requests("POST", PRICES).map((r) => r.body)).toEqual([{ provider: "anthropic", removed: true }]));
  });

  it("goes back to every model of a provider, and names KPMR's long-prompt prices for a model that has them", async () => {
    setUp({ list: [] });
    const tiered = catalogueModel({
      id: "cm_haiku",
      model_id: "claude-haiku-4-5",
      effective: { ...catalogueModel().effective, price_tiers: [{ above: 200000, input_price: "6", output_price: "22.5" }] as never },
    });
    modelsApi({ models: [catalogueModel(), tiered] });
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Set price" }));
    const dialog = await screen.findByRole("dialog", { name: "Set price" });
    await user.click(within(dialog).getByRole("combobox", { name: "Model" }));
    await user.click(await screen.findByRole("option", { name: "claude-haiku-4-5" }));
    expect(within(dialog).getByText(/KPMR's long-prompt and other unit prices follow the percentage/)).toBeInTheDocument();
    await user.click(within(dialog).getByRole("combobox", { name: "Model" }));
    await user.click(await screen.findByRole("option", { name: /Every model/ }));
    expect(within(dialog).getByRole("combobox", { name: "Model" })).toHaveTextContent("Every model");
    expect(within(dialog).queryByRole("spinbutton", { name: /Input price/ })).not.toBeInTheDocument();
  });

  it("shows a dash for a price neither the project nor KPMR sets", async () => {
    setUp({
      list: [priced({ effective: { input_price: "2.40", cache_read_price: "0.2" }, catalogue: { input_price: "3", output_price: "15" } })],
    });
    const { user } = await renderApp(projectPath("models?tab=prices"));
    const row = await screen.findByRole("gridcell", { name: /claude-sonnet-4-5/ });
    expect(row).toHaveTextContent("$2.40 / —");
    await user.click(row);
    const sheet = await screen.findByRole("dialog", { name: "claude-sonnet-4-5" });
    expect(await within(sheet).findByText("Prices now")).toBeInTheDocument();
    expect(sheet).toHaveTextContent("Output price—KPMR $15.00");
    expect(sheet).toHaveTextContent("Cache read price$0.20KPMR —");
  });

  it("saves only a percentage while it keeps the long-prompt prices set through the API", async () => {
    const tiers = [{ above: 200000, input_price: "6", output_price: "22.5" }];
    setUp({ list: [priced({ current: version({ prices: { price_tiers: tiers } as never }) })] });
    on("POST", PRICES, version());
    const { user } = await renderApp(projectPath("models?tab=prices&set=anthropic/claude-sonnet-4-5"));
    const dialog = await screen.findByRole("dialog", { name: "Change price" });
    await user.type(within(dialog).getByRole("spinbutton", { name: "Percentage of KPMR's price" }), "80");
    await user.click(within(dialog).getByRole("button", { name: "Save price" }));
    await waitFor(() =>
      expect(requests("POST", PRICES).map((r) => r.body)).toEqual([
        { provider: "anthropic", model_id: "claude-sonnet-4-5", prices: { price_tiers: tiers, currency: "USD" }, percent: "80" },
      ]),
    );
  });

  it("shows a gateway refusal of a line the file doesn't have without a line number", async () => {
    setUp({ list: [] });
    on("POST", `${PRICES}/batch`, apiError(400, "invalid_request", "Something is off.", { param: "prices[7].model_id" }));
    const { user } = await renderApp(projectPath("models?tab=prices"));
    await user.click(await screen.findByRole("button", { name: "Import CSV" }));
    const dialog = await screen.findByRole("dialog", { name: "Import prices" });
    const picker = dialog.querySelector('input[type="file"]') as HTMLInputElement;
    await user.upload(picker, new File(["provider,percent\nanthropic,80\n"], "prices.csv", { type: "text/csv" }));
    await user.click(await within(dialog).findByRole("button", { name: "Import" }));
    expect(await within(dialog).findByRole("alert")).toHaveTextContent(/^Something is off\.$/);
  });
});

describe("versionSummary", () => {
  const usd = pricesIn(moneyIn("USD"), "1");
  const v = (overrides: Partial<PriceVersionView>) => version({ prices: null, ...overrides });

  it("says what a version sets in one line", () => {
    expect(versionSummary(v({ removed: true }), usd)).toBe("KPMR's price again");
    expect(versionSummary(v({ prices: { input_price: "2" } }), usd)).toBe("$2.00 in");
    expect(versionSummary(v({ prices: { output_price: "8" } }), usd)).toBe("$8.00 out");
    expect(
      versionSummary(
        v({
          prices: {
            input_price: "2",
            output_price: "8",
            cache_read_price: "1",
            reasoning_price: "9",
            price_tiers: [{ above: 200000 }],
            unit_prices: [{}, {}],
          } as never,
          percent: "80",
        }),
        usd,
      ),
    ).toBe("$2.00 / $8.00 · 2 more prices · long prompts · 2 unit prices · 80% of KPMR");
    expect(versionSummary(v({ prices: { input_price: "2", currency: "EUR" } }), usd)).toBe("€2.00 in");
    expect(versionSummary(v({ prices: { input_price: "2", currency: "USD" } }), usd)).toBe("$2.00 in");
  });
});
