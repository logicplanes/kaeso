import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { act, screen, waitFor, within } from "@testing-library/react";
import { signedOut } from "~/test/fixtures";
import { sharedRow as row, sharedView as view } from "~/test/fixtures/share";
import { apiError, on, requests } from "~/test/network";
import { onScreen } from "~/test/phone";
import { atFixtureTime } from "~/test/clock";
import { applyLanguage } from "~/test/language";
import { renderApp } from "~/test/render";
import type { SharedLimit, SharedView } from "~/api/generated/types";
import { leadOf, outlook, paceOf } from "./shared-budgets";
import { EXPIRED, REVOKED } from "./shared-page";
import { asShown, breakdownTitle, breakdownsOf, csvName, csvOf, periodShort, periodWords, providerNames, rowLabel } from "./shared-view";

const TOKEN = "9fQ2kX7mVb3pL8rT1wZ5yH4uJ6sD0gA2cE7nM1qR3tU";

async function opened(v = view(), locale: "en" | "zh-CN" = "en", width = 1440) {
  if (width < 600) onScreen({ width, height: 844, touch: true });
  else onScreen({ width, height: 900 });
  signedOut();
  on("GET", "share/:token", v);
  const { user } = await renderApp(`/share/${TOKEN}`, { locale });
  await screen.findByRole("heading", { level: 1 });
  return user;
}

let size = { width: 1392, height: 560 };
beforeEach(() => {
  // The browser the tests run in has none.
  vi.stubGlobal("print", vi.fn());
  size = { width: 1392, height: 560 };
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockImplementation(() => size.width);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockImplementation(() => size.height);
});
afterEach(() => vi.restoreAllMocks());

const steps = (requests: number[]) => {
  const none = requests.map(() => 0);
  return {
    requests,
    errors: none,
    input_tokens: requests,
    output_tokens: none,
    cache_read_tokens: none,
    cache_write_tokens: none,
    cost: null,
    tool_calls: null,
  };
};
const used = (requests: number) => ({
  requests,
  errors: 0,
  input_tokens: requests,
  output_tokens: 0,
  cache_read_tokens: 0,
  cache_write_tokens: 0,
  cost: null,
  tool_calls: null,
});
/** What a group used on two days, and as much on the first of them a week earlier. */
const part = (id: { key?: string; name?: string; number?: number }, first: number, second: number, was = first) => ({
  key: null,
  name: null,
  number: null,
  ...id,
  sum: used(first + second),
  compared: used(first),
  before: used(was),
  change: used(first - was),
  steps: steps([first, second]),
  steps_before: steps([was, was]),
});
const flat = { groups: null, other: null, groups_total: null };
const GPT = { key: "openai/gpt-5.4-mini", name: "GPT-5.4 mini" };
const splitOf = (by: string, groups: object[]) =>
  ({
    by,
    step: "day",
    time_zone: "UTC",
    from: "2026-10-13",
    to: "2026-10-14",
    before_from: "2026-10-06",
    before_to: "2026-10-07",
    before_counted: "whole",
    counted_since: null,
    compared_until: "2026-10-14T00:00:00Z",
    currency: "USD",
    steps: ["2026-10-13", "2026-10-14"],
    steps_before: ["2026-10-06", "2026-10-07"],
    first_partial: false,
    last_partial: false,
    total: part({}, 120, 80, 100),
    groups,
    other: null,
    groups_total: groups.length,
  }) as unknown as SharedView["splits"][number];
/** An organization's page with two projects, and which of them uses which model. */
const board = (over: Partial<SharedView> = {}) =>
  view({
    title: "Northwind Labs usage",
    project: null,
    splits: [
      splitOf("project", [
        { ...part({ name: "Checkout" }, 80, 50, 60), groups: [part(GPT, 80, 50, 60)], other: null, groups_total: 1 },
        { ...part({ name: "Search" }, 40, 30), groups: [part({ key: "acme/house-model" }, 40, 30)], other: null, groups_total: 1 },
      ]),
      splitOf("model", [{ ...part(GPT, 80, 50, 60), ...flat }]),
      splitOf("member", [
        { ...part({ number: 1 }, 100, 80), ...flat },
        { ...part({ name: "Ada Okafor" }, 20, 0), ...flat },
      ]),
      splitOf("provider", [{ ...part({ key: "openai", name: "OpenAI" }, 120, 80), ...flat }]),
    ],
    breakdowns: [{ by: "client", rows: [row({ key: "claude-code", requests: 200 })] }],
    ...over,
  });
const tile = (name: string) => screen.getByRole("region", { name });
const tabs = () => screen.getAllByRole("tab").map((t) => t.textContent);

describe("a shared link's page", () => {
  it("says who shares, what, for which days and how fresh, to someone without an account", async () => {
    await opened();
    expect(screen.getByRole("heading", { name: "Checkout usage", level: 1 })).toBeInTheDocument();
    expect(screen.getByText("Checkout assistant · Northwind Labs")).toBeInTheDocument();
    expect(document.querySelector(`img[src="/platform/v1/share/${TOKEN}/picture"]`)).toBeInTheDocument();
    expect(screen.getByText("13 October to 14 October 2026")).toBeInTheDocument();
    // The reader's own clock.
    expect(
      screen.getByText(`Up to date, ${new Date("2026-10-14T09:30:00Z").toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}`),
    ).toBeInTheDocument();
    expect(screen.getByText("You can view this page until 13 Nov 2026.")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /^Made with Kaeso/ })).toHaveAttribute("href", "https://kaeso.app");
    expect(requests("GET", "share/:token").map((r) => r.path)).toEqual([`/platform/v1/share/${TOKEN}`]);
  });

  it("says how much, against when, who made the difference and what the figure is", async () => {
    await opened(board());
    expect(screen.getByText("200")).toBeInTheDocument();
    expect(screen.getByText("20% more than a week earlier, mostly Checkout")).toBeInTheDocument();
    expect(screen.getByText("Questions apps and people sent to models")).toBeInTheDocument();
    expect(screen.queryByText("Cost")).not.toBeInTheDocument();
    expect(within(tile("Checkout")).getByText("GPT-5.4 mini")).toBeInTheDocument();
    expect(within(tile("Search")).getByText("house-model")).toBeInTheDocument();
  });

  it("explains each figure one chooses", async () => {
    const user = await opened(board({ costs: true, metric: "cost" }));
    expect(screen.getByText("What the models' providers charged for 200 requests")).toBeInTheDocument();
    for (const [name, words] of [
      ["Tokens", "Text read and written, in pieces of about four letters"],
      ["Failed", "Requests that got no answer"],
      ["Requests", "Questions apps and people sent to models"],
    ] as const) {
      await user.click(screen.getByRole("radio", { name }));
      expect(await screen.findByText(words)).toBeInTheDocument();
    }
  });

  it("shows costs in the organization's currency, never in dollars", async () => {
    await opened(
      view({
        costs: true,
        currency: "EUR",
        metric: "cost",
        days: [row({ key: "2026-10-13", cost: "11", converted_cost: "10.08" }), row({ cost: "2.2", converted_cost: "2.02" })],
        previous_days: [],
      }),
    );
    expect(screen.getByText("€12.10")).toBeInTheDocument();
    expect(screen.getByText("Nothing before it to compare with")).toBeInTheDocument();
    expect(document.body).not.toHaveTextContent("$");
  });

  it("is cut by project, model, member, provider and app, and by nothing the link leaves out", async () => {
    const user = await opened(board());
    expect(tabs()).toEqual(["Projects", "Models", "Members", "Providers", "Apps"]);
    await user.click(screen.getByRole("tab", { name: "Members" }));
    expect(tile("Member 1")).toBeInTheDocument();
    expect(tile("Ada Okafor")).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Apps" }));
    expect(tile("Claude Code")).toBeInTheDocument();
    // Apps have no days of their own, yet the sum's days stay.
    expect(screen.getByRole("slider", { name: "Over the period" })).toBeInTheDocument();
  });

  it("opens a tile and leads back, by its button and with Escape", async () => {
    const user = await opened(board());
    await user.click(within(tile("Checkout")).getByRole("button", { name: /^Checkout, 130/ }));
    expect(screen.getByRole("button", { name: "All projects" })).toHaveFocus();
    expect(screen.getByText("33% more than a week earlier")).toBeInTheDocument();
    expect(screen.queryByRole("tablist", { name: "Where it went" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "All projects" }));
    expect(screen.getByRole("tablist", { name: "Where it went" })).toBeInTheDocument();
    await user.click(within(tile("Search")).getByRole("button", { name: /^Search/ }));
    await user.keyboard("{Escape}");
    expect(screen.getByText("20% more than a week earlier, mostly Checkout")).toBeInTheDocument();
  });

  it("shows a day one holds, with the same day a week earlier, and lets it go again", async () => {
    const user = await opened(board());
    const strip = screen.getByRole("slider", { name: "Over the period" });
    act(() => strip.focus());
    await user.keyboard("{Home}{Enter}");
    expect(screen.getByText(/13 Oct/, { selector: "p" })).toBeInTheDocument();
    expect(screen.getByText("A week earlier: 100")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.getByText("20% more than a week earlier, mostly Checkout")).toBeInTheDocument();
  });

  it("shows the board as a table and as tiles again", async () => {
    const user = await opened(board());
    await user.click(screen.getByRole("button", { name: "View as table" }));
    const rows = within(screen.getByRole("table")).getAllByRole("row");
    expect(rows.map((r) => [...r.children].map((c) => c.textContent))).toEqual([
      ["Projects", "Share", "Requests", "Tokens", "Failed"],
      [expect.stringMatching(/Checkout$/), "65%", "130", "130", "0"],
      [expect.stringMatching(/Search$/), "35%", "70", "70", "0"],
    ]);
    await user.click(screen.getByRole("button", { name: "View as tiles" }));
    expect(tile("Checkout")).toBeInTheDocument();
  });

  it("shows a page from before groups had days, with providers added up", async () => {
    const user = await opened();
    expect(tabs()).toEqual(["Models", "Members", "Providers"]);
    await user.click(screen.getByRole("tab", { name: "Providers" }));
    expect(within(tile("OpenAI")).getByRole("button", { name: "OpenAI, 150" })).toBeInTheDocument();
  });

  it("says when fixed numbers were counted, and leaves out what the link hides", async () => {
    await opened(view({ live: false, expires_at: null, made_with_kaeso: false, organization: "", project: null }));
    expect(screen.getByText(/^Counted 14 Oct 2026/)).toBeInTheDocument();
    expect(screen.queryByText(/Northwind Labs/)).not.toBeInTheDocument();
    expect(screen.queryByText(/You can view this page/)).not.toBeInTheDocument();
    expect(screen.queryByRole("link", { name: /^Made with Kaeso/ })).not.toBeInTheDocument();
  });

  it("says when its link was made where a gateway from before tells no more", async () => {
    await opened(view({ live: false, as_of: undefined as never }));
    expect(screen.getByText(/^Counted 14 Oct 2026/)).toBeInTheDocument();
  });

  it("says when nothing was used", async () => {
    await opened(view({ days: [], previous_days: [], breakdowns: [{ by: "model", rows: [] }] }));
    expect(screen.getByText("Nothing was used in this period.")).toBeInTheDocument();
    expect(screen.getByText("13 October to 14 October 2026")).toBeInTheDocument();
    expect(screen.queryByRole("tablist")).not.toBeInTheDocument();
  });

  it("shows its sum alone where the link leaves every part out", async () => {
    await opened(view({ breakdowns: [], splits: [] }));
    expect(screen.getByText("200")).toBeInTheDocument();
    expect(screen.queryByRole("tab", { name: "Models" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "View as table" })).not.toBeInTheDocument();
  });

  it("starts with requests where its link asks for a figure no tile can be as large as", async () => {
    await opened(board({ metric: "cache" }));
    expect(screen.getByRole("radio", { name: "Requests" })).toBeChecked();
  });

  it("lets a held day go with Escape from anywhere on the page, before it closes a tile", async () => {
    const user = await opened(board());
    await user.click(within(tile("Checkout")).getByRole("button", { name: /^Checkout, 130/ }));
    act(() => screen.getByRole("slider", { name: "Over the period" }).focus());
    await user.keyboard("{Home}{Enter}");
    act(() => screen.getByRole("button", { name: "All projects" }).focus());
    await user.keyboard("a{Escape}");
    expect(screen.getByText("33% more than a week earlier")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.getByRole("tablist", { name: "Where it went" })).toBeInTheDocument();
  });

  it("closes an open list of figures with Escape before the tile", async () => {
    const user = await opened(board(), "en", 1000);
    await user.click(within(tile("Checkout")).getByRole("button", { name: /^Checkout, 130/ }));
    await user.click(screen.getByRole("combobox", { name: "Metric to chart" }));
    expect(await screen.findByRole("listbox")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("listbox")).not.toBeInTheDocument());
    expect(screen.getByRole("button", { name: "All projects" })).toBeInTheDocument();
  });

  it("opens an app, which has no days, without the strip", async () => {
    const user = await opened(board());
    await user.click(screen.getByRole("tab", { name: "Apps" }));
    await user.click(within(tile("Claude Code")).getByRole("button", { name: /^Claude Code/ }));
    expect(screen.queryByRole("slider")).not.toBeInTheDocument();
    expect(screen.getByText("Questions apps and people sent to models")).toBeInTheDocument();
    expect(screen.queryByText(/earlier/)).not.toBeInTheDocument();
  });

  it("says that apps are counted for the whole period where one points at a day", async () => {
    const user = await opened(board());
    await user.click(screen.getByRole("tab", { name: "Apps" }));
    act(() => screen.getByRole("slider", { name: "Over the period" }).focus());
    await user.keyboard("{Home}{Enter}");
    expect(screen.getByText("A week earlier: 100 · Apps are shown for the whole period")).toBeInTheDocument();
  });

  it("gathers the small ones and says of them together how that changed", async () => {
    const many = splitOf(
      "project",
      [["Checkout", 900, 900] as const, ...["Ants", "Bees", "Cats"].map((n) => [n, 3, 2] as const)].map(([name, now, was]) => ({
        ...part({ name }, now, 0, was),
        ...flat,
      })),
    );
    // By their tokens all four are as large, so none is small.
    const wordy = many.groups.map((g) => ({ ...g, sum: { ...g.sum, input_tokens: 900 } }));
    const user = await opened(board({ splits: [{ ...many, groups: wordy, total: part({}, 909, 0, 906) } as never] }));
    await user.click(screen.getByRole("button", { name: /3 more/ }));
    expect(screen.getByText("9")).toBeInTheDocument();
    expect(screen.getByText("50% more than a week earlier")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "View as table" }));
    expect(screen.queryByText("Checkout")).not.toBeInTheDocument();
    expect(screen.getByText("Bees")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "View as tiles" }));
    await user.click(screen.getByRole("radio", { name: "Tokens" }));
    expect(await screen.findByRole("tablist", { name: "Where it went" })).toBeInTheDocument();
    expect(tile("Checkout")).toBeInTheDocument();
  });

  it("names the hours of a single day by the install's clocks, in winter and in summer", async () => {
    const hours = {
      ...splitOf("model", [{ ...part(GPT, 3, 4), ...flat }]),
      step: "hour",
      time_zone: "Europe/Berlin",
      steps: ["2026-10-14T08:00:00Z", "2026-10-14T09:00:00Z"],
    };
    await opened(board({ from: "2026-10-14", splits: [hours as never], breakdowns: [] }));
    expect(screen.getByText("14 October 2026")).toBeInTheDocument();
    expect(screen.getByText("10:00")).toBeInTheDocument();
  });

  it("lists the days' figures in the table where one points at a day, and one group alone where it is open", async () => {
    const user = await opened(board());
    await user.click(screen.getByRole("tab", { name: "Members" }));
    await user.click(within(tile("Ada Okafor")).getByRole("button", { name: /^Ada Okafor/ }));
    await user.click(screen.getByRole("button", { name: "View as table" }));
    const rows = () =>
      within(screen.getByRole("table"))
        .getAllByRole("row")
        .slice(1)
        .map((r) => r.textContent);
    expect(rows()).toEqual([expect.stringMatching(/Ada Okafor100%20/)]);
    await user.click(screen.getByRole("button", { name: "All members" }));
    act(() => screen.getByRole("slider", { name: "Over the period" }).focus());
    await user.keyboard("{End}{Enter}");
    expect(rows()[0]).toMatch(/Member 1100%80/);
  });

  it.each([
    [0, "Nothing was charged for these requests."],
    [200, "No price is known for these requests."],
    [50, "No costs were counted for these requests."],
    [null, "No costs were counted for these requests."],
  ])("says why there is no cost to show, with %s of 200 requests without a price", async (unpriced, says) => {
    const free = splitOf("project", [{ ...part({ name: "Checkout" }, 120, 80, 100), ...flat }]);
    const zero = { ...free.total, sum: { ...free.total.sum, cost: "0" }, steps: { ...free.total.steps, cost: ["0", "0"] } };
    const user = await opened(board({ costs: true, metric: "cost", unpriced, splits: [{ ...free, total: zero } as never], breakdowns: [] }));
    expect(screen.getByText(says)).toBeInTheDocument();
    expect(screen.queryByText("Every request was answered.")).not.toBeInTheDocument();
    expect(screen.queryByRole("slider")).not.toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: "Requests" }));
    expect(tile("Checkout")).toBeInTheDocument();
  });

  it("explains the marks of the time before only while the bars have room for them", async () => {
    const watching = new Set<() => void>();
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(private readonly read: () => void) {}
        observe = () => void watching.add(this.read);
        unobserve = () => void watching.delete(this.read);
        disconnect = () => void watching.delete(this.read);
      },
    );
    await opened(board());
    expect(screen.getByText("A week earlier")).toBeInTheDocument();
    const wide = (width: number) => {
      size.width = width;
      act(() => watching.forEach((read) => read()));
    };
    wide(14);
    expect(screen.queryByText("A week earlier")).not.toBeInTheDocument();
    wide(1392);
    expect(screen.getByText("A week earlier")).toBeInTheDocument();
  });

  it("goes back to all where the open one has nothing of another figure", async () => {
    const user = await opened(board({ breakdowns: [] }));
    await user.click(within(tile("Checkout")).getByRole("button", { name: /^Checkout, 130/ }));
    await user.click(screen.getByRole("radio", { name: "Failed" }));
    expect(screen.getByText("Every request was answered.")).toBeInTheDocument();
    expect(screen.getByRole("tablist", { name: "Where it went" })).toBeInTheDocument();
  });

  it("keeps the period and the figures to choose where the link has no parts, at every width", async () => {
    await opened(view({ breakdowns: [], splits: [] }), "en", 1000);
    expect(screen.getByRole("combobox", { name: "Metric to chart" })).toBeInTheDocument();
    expect(screen.getByText("13 October to 14 October 2026")).toBeInTheDocument();
  });

  it("compares no day where nothing was counted before", async () => {
    const splits = board().splits.map((s) => ({ ...s, before_counted: "none" as const }));
    const user = await opened(board({ splits }));
    act(() => screen.getByRole("slider", { name: "Over the period" }).focus());
    await user.keyboard("{Home}{Enter}");
    expect(screen.queryByText(/earlier:/)).not.toBeInTheDocument();
  });

  it("says in red what failed much more, and shows no share of nothing", async () => {
    const failing = (now: number, was: number) => {
      const p = part({ name: "Checkout" }, 100, 0);
      const e = (n: number) => ({ ...used(100), errors: n });
      return { ...p, sum: e(now), compared: e(now), before: e(was), steps: { ...p.steps, errors: [now, 0] }, groups: null, other: null, groups_total: null };
    };
    const calm = failing(20, 20);
    const all = { ...splitOf("project", [failing(80, 10), { ...calm, name: "Search" }]), total: failing(100, 30) };
    const user = await opened(
      board({ metric: "errors", splits: [all] as never, breakdowns: [{ by: "client", rows: [row({ key: "claude-code", errors: 0 })] }] }),
    );
    expect(screen.getByText("Failed much more")).toBeInTheDocument();
    await user.click(screen.getByRole("tab", { name: "Apps" }));
    await user.click(screen.getByRole("button", { name: "View as table" }));
    expect(within(screen.getByRole("table")).getByText("–")).toBeInTheDocument();
  });

  it("explains its blue where something grew the most, and says on a phone whose numbers they are", async () => {
    const fast = splitOf("model", [
      { ...part(GPT, 90, 0, 20), ...flat },
      { ...part({ key: "acme/house-model" }, 30, 80, 80), ...flat },
    ]);
    await opened(view({ splits: [{ ...fast, other: part({}, 5, 5), groups_total: 4 } as never], breakdowns: [] }), "en", 390);
    expect(screen.getByText("Grew the most")).toBeInTheDocument();
    expect(screen.getByText("Checkout assistant · Northwind Labs")).toBeInTheDocument();
  });

  it("gives a project the colour the console gives it, and one whose colour isn't told a plain letter", async () => {
    const splits = [
      splitOf("project", [
        { ...part({ name: "Checkout" }, 9, 9), swatch: 0, ...flat },
        { ...part({ name: "Search" }, 9, 9), swatch: null, ...flat },
      ]),
    ];
    await opened(board({ splits }));
    const letter = (name: string, of: string) => within(tile(name)).getAllByText(of)[0] as HTMLElement;
    expect(letter("Checkout", "C").style.backgroundColor).not.toBe("");
    expect(letter("Search", "S").style.backgroundColor).toBe("");
  });

  it.each([
    [320, ["Projects", "Models"], "combobox"],
    [768, ["Projects", "Models", "Members"], "combobox"],
    [1024, ["Projects", "Models", "Members", "Providers", "Apps"], "combobox"],
    [1440, ["Projects", "Models", "Members", "Providers", "Apps"], "radiogroup"],
    [640, ["Projects", "Models", "Members"], "combobox"],
  ])("cuts no word at %i px: the parts that fit stand, the others behind More", async (width, stand, measure) => {
    await opened(board(), "en", width);
    expect(tabs()).toEqual(stand);
    expect(!!screen.queryByRole("button", { name: "More" })).toBe(stand.length < 5);
    expect(screen.getByRole(measure, { name: "Metric to chart" })).toBeInTheDocument();
  });

  it("saves its rows as CSV and prints", async () => {
    const user = await opened();
    const saved: string[] = [];
    vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:x");
    vi.spyOn(URL, "revokeObjectURL").mockReturnValue();
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
      saved.push(this.download);
    });
    await user.click(screen.getByRole("button", { name: "CSV" }));
    expect(saved).toEqual(["checkout-usage-2026-10-13-2026-10-14.csv"]);
    const print = vi.fn();
    vi.stubGlobal("print", print);
    await user.click(screen.getByRole("button", { name: "Print" }));
    expect(print).toHaveBeenCalledOnce();
    vi.unstubAllGlobals();
  });

  it("offers no printing where the browser has none", async () => {
    vi.stubGlobal("print", undefined);
    await opened();
    expect(screen.queryByRole("button", { name: "Print" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "CSV" })).toBeInTheDocument();
    vi.unstubAllGlobals();
  });

  const sheet = () => within(document.querySelector('[data-stage="paper"]') as HTMLElement);
  const print = (does: string) => act(() => void window.dispatchEvent(new Event(does)));

  it("has every row on paper, where nothing opens, and the time by the install's clocks", async () => {
    await opened(board());
    print("beforeprint");
    expect(
      sheet()
        .getAllByRole("table")
        .map((x) => within(x).getAllByRole("columnheader")[0]?.textContent),
    ).toEqual(["Projects", "Providers", "Apps", "Models", "Members"]);
    expect(sheet().getByText("Counted on 14 October 2026 at 09:30 UTC")).toBeInTheDocument();
    for (const role of ["tab", "button", "slider"]) if (role !== "slider") expect(sheet().queryByRole(role)).not.toBeInTheDocument();
    expect(sheet().queryByText(/You can view this page/)).not.toBeInTheDocument();
    print("afterprint");
    expect(document.querySelector('[data-stage="paper"]')).not.toBeInTheDocument();
  });

  it("prints by the reader's own clocks where the browser doesn't know the install's zone yet", async () => {
    await opened(board({ time_zone: "America/Not_Yet" }));
    print("beforeprint");
    expect(sheet().getByText(/^Counted on 14 October 2026 at /)).toBeInTheDocument();
    print("afterprint");
  });

  it("prints what is on the screen, which stays as it was, focus and all", async () => {
    const user = await opened(board());
    await user.click(screen.getByRole("tab", { name: "Models" }));
    await user.click(screen.getByRole("radio", { name: "Tokens" }));
    const button = screen.getByRole("button", { name: "Print" });
    act(() => button.focus());
    print("beforeprint");
    expect(sheet().getByText(/^Text read and written, in pieces of about four letters/)).toBeInTheDocument();
    expect(sheet().getByRole("group", { name: "Models" })).toBeInTheDocument();
    print("afterprint");
    expect(button).toHaveFocus();
    expect(screen.getByRole("tab", { name: "Models" })).toHaveAttribute("aria-selected", "true");
  });

  it("has the cost beside the requests on paper", async () => {
    await opened(board({ costs: true, metric: "cost", project: "Checkout assistant" }));
    print("beforeprint");
    expect(
      within(screen.getAllByRole("table")[0] as HTMLElement)
        .getAllByRole("columnheader")
        .map((h) => h.textContent),
    ).toEqual(["Projects", "Share", "Requests", "Cost"]);
    print("afterprint");
  });

  it("shows members on paper only where its link does", async () => {
    await opened(asShown(board(), { costs: false, members: false, keys: false, projects: false, organization: false, parts: ["member"] }));
    print("beforeprint");
    expect(sheet().queryByText("Members")).not.toBeInTheDocument();
    expect(sheet().queryByText("Ada Okafor")).not.toBeInTheDocument();
    print("afterprint");
  });

  describe("on a phone", () => {
    it("names its two buttons for screen readers, and keeps two parts behind More", async () => {
      size = { width: 358, height: 0 };
      const user = await opened(board(), "en", 390);
      expect(screen.getByRole("button", { name: "Download as CSV" })).toBeInTheDocument();
      expect(screen.getByRole("button", { name: "Print or save as PDF" })).toBeInTheDocument();
      expect(tabs()).toEqual(["Projects", "Models", "Members"]);
      await user.click(screen.getByRole("button", { name: "More" }));
      await user.click(await screen.findByRole("menuitem", { name: "Apps" }));
      expect(tabs(), "in the last one's place").toEqual(["Projects", "Models", "Apps"]);
      expect(screen.getByRole("combobox", { name: "Metric to chart" })).toHaveTextContent("Requests");
    });
  });

  it("shows a spend budget in the currency it was set in", async () => {
    signedOut();
    on(
      "GET",
      "share/:token",
      view({
        kind: "budget",
        costs: true,
        currency: "EUR",
        breakdowns: [],
        days: [],
        previous_days: [],
        limits: [
          {
            level: "project",
            name: null,
            number: null,
            kind: "spend_budget",
            model: null,
            period: "total",
            amount: "40",
            currency: "EUR",
            used: "12.1",
            hard: true,
            resets_at: null,
          },
        ],
      }),
    );
    await renderApp(`/share/${TOKEN}`);

    expect(await screen.findByText("€12.10")).toBeInTheDocument();
    expect(screen.getByText("of €40.00")).toBeInTheDocument();
  });

  describe("at noon of the fixtures' day", () => {
    atFixtureTime();

    it("shows a project's budgets with what they used and where they're heading", async () => {
      signedOut();
      on(
        "GET",
        "share/:token",
        view({
          kind: "budget",
          title: "Checkout budgets",
          breakdowns: [],
          days: [],
          previous_days: [],
          limits: [
            {
              level: "project",
              name: null,
              number: null,
              kind: "spend_budget",
              model: null,
              period: "month",
              amount: "50",
              currency: "USD",
              used: "12.5",
              hard: true,
              resets_at: "2026-11-01T00:00:00Z",
            },
            {
              level: "member",
              name: null,
              number: 1,
              kind: "request_rate",
              model: "openai/gpt-5.4-mini",
              period: "minute",
              amount: "60",
              currency: null,
              used: "6",
              hard: true,
              resets_at: null,
            },
            {
              level: "key",
              name: "checkout-web",
              number: null,
              kind: "token_budget",
              model: null,
              period: "total",
              amount: "1000",
              currency: null,
              used: null,
              hard: false,
              resets_at: null,
            },
            {
              level: "key",
              name: null,
              number: 2,
              kind: "token_budget",
              model: null,
              period: "day",
              amount: "100000000",
              currency: null,
              used: "10624184",
              hard: true,
              resets_at: "2026-10-16T00:00:00Z",
            },
          ],
        }),
      );
      await renderApp(`/share/${TOKEN}`);

      const own = await screen.findByRole("region", { name: "The project, Spend budget · Per month" });
      expect(screen.getByText("of the project's budget is used")).toBeInTheDocument();
      expect(within(own).getByText("$12.50")).toBeInTheDocument();
      expect(within(own).getByRole("meter")).toHaveAttribute("value", "25");
      const rate = screen.getByRole("region", { name: "Member 1, Request rate · Per minute · openai/gpt-5.4-mini" });
      expect(rate).toHaveTextContent("6 of 60");
      const unknown = screen.getByRole("region", { name: /^checkout-web, Token budget/ });
      expect(unknown).toHaveTextContent("Only alerts once it's used up");
      expect(within(unknown).queryByRole("meter")).not.toBeInTheDocument();
      const key = screen.getByRole("region", { name: /^Key 2, Token budget/ });
      expect(key).toHaveTextContent("10.6M of 100M");
      expect(key).toHaveTextContent("Heading for 21.2M at this pace");
      expect(screen.getByText("How much of the time has passed")).toBeInTheDocument();
    });
  });

  it("says when the project has nothing to show", async () => {
    signedOut();
    on("GET", "share/:token", view({ kind: "budget", limits: [] }));
    await renderApp(`/share/${TOKEN}`);
    expect(await screen.findByText("The project has no limits or budgets that this link shows.")).toBeInTheDocument();
  });

  it("asks a member to sign in for a members-only link", async () => {
    signedOut();
    on("GET", "share/:token", apiError(401, "authentication", "This link is for the organization's members; sign in to see it."));
    await renderApp(`/share/${TOKEN}`);
    expect(await screen.findByRole("heading", { name: "This page is for members", level: 1 })).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Sign in" })).toHaveAttribute("href", `/sign-in?next=${encodeURIComponent(`/share/${TOKEN}`)}`);
  });

  it("tells a member whose sign-in the organization doesn't accept what it asks for, not that the link is gone", async () => {
    signedOut();
    on("GET", "share/:token", apiError(403, "permissiatdenied", "This organization requires two-factor authentication; set it up, then sign in again."));
    await renderApp(`/share/${TOKEN}`);
    expect(await screen.findByRole("heading", { name: "Your sign-in doesn't open this organization", level: 1 })).toBeInTheDocument();
    expect(screen.getByText("This organization requires two-factor authentication; set it up, then sign in again.")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: "Sign in again" })).toHaveAttribute("href", `/sign-in?next=${encodeURIComponent(`/share/${TOKEN}`)}`);
    expect(screen.queryByText("This link doesn't work")).not.toBeInTheDocument();
  });

  it.each([
    [404, EXPIRED, "This link has expired"],
    [404, REVOKED, "This link was turned off"],
    [404, "This shared link doesn't exist, has expired or was revoked.", "This link doesn't work"],
    [503, "The gateway is starting.", "The numbers couldn't load"],
  ])("answers %d %s with a page of its own", async (status, message, title) => {
    signedOut();
    on("GET", "share/:token", apiError(status, status === 404 ? "not_found" : "unavailable", message));
    await renderApp(`/share/${TOKEN}`);
    expect(await screen.findByRole("heading", { name: title, level: 1 })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Try again" }) !== null).toBe(status === 503);
  });
});

it("loads the page anew on a press where the gateway can't be reached", async () => {
  signedOut();
  on("GET", "share/:token", () => {
    throw new TypeError("Failed to fetch");
  });
  const { user } = await renderApp(`/share/${TOKEN}`);
  const reload = vi.spyOn(window.location, "reload").mockImplementation(() => undefined);
  await user.click(await screen.findByRole("button", { name: "Try again" }));
  expect(reload).toHaveBeenCalledOnce();
  reload.mockRestore();
});

describe("a preview as the link shows it", () => {
  const all = view({
    costs: true,
    member: "Ada Okafor",
    days: [row({ cost: "2" })],
    breakdowns: [
      { by: "member", rows: [row({ key: null, name: "Ada Okafor", number: 1, cost: "2" })] },
      { by: "key", rows: [row({ key: "source", name: "Laptop", number: 1 })] },
      { by: "project", rows: [row({ key: null, name: "Checkout", number: 1 })] },
    ],
    limits: ["spend_budget", "token_budget"].map((kind) => ({
      level: kind === "spend_budget" ? "member" : "key",
      name: "named",
      number: 3,
      kind,
      model: null,
      period: "month",
      amount: "5",
      used: "1",
      hard: true,
      resets_at: null,
    })),
  });
  const hide = { costs: false, members: false, keys: false, projects: false, organization: false, parts: [] };
  const names = (v: typeof all) => v.breakdowns.map((b) => rowLabel(b.by, b.rows[0] as never));

  it("leaves everything in when nothing is hidden", () => {
    const v = asShown(all, hide, { title: "Mine" });
    expect(v).toMatchObject({ title: "Mine", costs: true, organization: "Northwind Labs", member: "Ada Okafor" });
    expect(names(v)).toEqual(["Ada Okafor", "Laptop", "Checkout"]);
  });

  it("takes out each thing that is hidden, and nothing beside it", () => {
    expect(names(asShown(all, { ...hide, members: true }))).toEqual(["Member 1", "Laptop", "Checkout"]);
    expect(names(asShown(all, { ...hide, keys: true }))).toEqual(["Ada Okafor", "Source 1", "Checkout"]);
    expect(names(asShown(all, { ...hide, projects: true }))).toEqual(["Ada Okafor", "Laptop", "Project 1"]);
    expect(asShown(all, { ...hide, members: true }).limits.map((l) => l.name)).toEqual([null, "named"]);
    expect(asShown(all, { ...hide, keys: true }).limits.map((l) => l.name)).toEqual(["named", null]);
    expect(asShown(all, { ...hide, members: true }).project).toBe("Checkout assistant");
    expect(asShown(view({ project: null }), hide).project).toBeNull();
    expect(asShown(all, { ...hide, organization: true })).toMatchObject({ organization: "", organization_picture: false });
    const free = asShown(all, { ...hide, costs: true });
    expect(free.costs).toBe(false);
    expect(free.days[0]).toMatchObject({ cost: null, converted_cost: null });
    expect(free.limits.map((l) => l.kind)).toEqual(["token_budget"]);
  });
});

describe("what the page says in words", () => {
  it("names a period without a year said twice", () => {
    expect(periodWords({ from: "2026-10-14", to: "2026-10-14" })).toBe("14 October 2026");
    expect(periodWords({ from: "2026-10-01", to: "2026-10-14" })).toBe("1 October to 14 October 2026");
    expect(periodWords({ from: "2025-12-20", to: "2026-01-05" })).toBe("20 December 2025 to 5 January 2026");
  });

  it("says it shorter on a phone", async () => {
    expect(periodShort({ from: "2026-10-14", to: "2026-10-14" })).toBe("14 Oct 2026");
    expect(periodShort({ from: "2026-10-01", to: "2026-10-14" })).toBe("1 Oct \u2013 14 Oct 2026");
    expect(periodShort({ from: "2025-12-20", to: "2026-01-05" })).toBe("20 Dec 2025 \u2013 5 Jan 2026");
    await applyLanguage("zh-CN");
    expect(periodShort({ from: "2026-10-01", to: "2026-10-14" })).toBe("2026年10月1日 \u2013 10月14日");
    await applyLanguage("en");
  });

  it("puts the year first in Chinese", async () => {
    await applyLanguage("zh-CN");
    expect(periodWords({ from: "2026-10-01", to: "2026-10-14" })).toBe("2026年10月1日 至 10月14日");
    expect(periodWords({ from: "2025-12-20", to: "2026-01-05" })).toBe("2025年12月20日 至 2026年1月5日");
    await applyLanguage("en");
  });
});

describe("the rows as CSV", () => {
  it("hold every day and breakdown, routes as they are, and keep a name from being a formula", () => {
    const v = view({
      costs: true,
      days: [row({ cost: "2" })],
      breakdowns: [
        { by: "key", rows: [row({ key: null, name: "=SUM(1)", cost: "1.5" }), row({ key: null, number: 2 })] },
        { by: "route", rows: [row({ key: "openai_chat:openai_chat:openai", name: "OpenAI" })] },
      ],
    });
    expect(csvOf(v).split("\r\n")).toEqual([
      "group,name,requests,failed_requests,input_tokens,output_tokens,cache_read_tokens,cache_write_tokens,tool_calls,cost_usd",
      "day,2026-10-14,120,6,1000,500,500,0,0,2",
      "key,'=SUM(1),120,6,1000,500,500,0,0,1.5",
      "key,Key 2,120,6,1000,500,500,0,0,",
      "route,openai_chat:openai_chat:openai,120,6,1000,500,500,0,0,",
      "",
    ]);
  });

  it("hold a project's limits for a budget", () => {
    const v = view({
      kind: "budget",
      title: "…",
      limits: [
        { level: "key", name: null, number: 2, kind: "token_budget", model: null, period: "day", amount: "10", used: null, hard: true, resets_at: null },
      ],
    });
    expect(csvOf(v).split("\r\n")[1]).toBe("key,2,token_budget,day,,10,,");
    expect(csvName(v)).toBe("usage-2026-10-13-2026-10-14.csv");
  });
});

describe("rows nobody recorded a name for", () => {
  it("stay in the CSV without one, and lead to no provider", () => {
    const v = view({
      days: [row({ key: null })],
      breakdowns: [{ by: "route", rows: [row({ key: null, name: "Lost" }), row({ key: "a:b:openai", name: "OpenAI" })] }],
    });
    expect(
      csvOf(v)
        .split("\r\n")
        .slice(1, 3)
        .map((line) => line.split(",").slice(0, 3)),
    ).toEqual([
      ["day", "", "120"],
      ["route", "", "120"],
    ]);
    expect([...providerNames(v)]).toEqual([["openai", "OpenAI"]]);
    expect(breakdownsOf(v)[0]?.rows.map((r) => r.key)).toEqual(["openai"]);
    const limit = {
      level: "project",
      name: null,
      number: null,
      kind: "request_budget",
      model: null,
      period: "day",
      amount: "9",
      used: null,
      hard: true,
      resets_at: null,
    };
    expect(csvOf(view({ kind: "budget", limits: [limit] })).split("\r\n")[1]).toBe("project,,request_budget,day,,9,,");
  });

  it("every breakdown has a title, one the console doesn't know its own word", () => {
    expect(["model", "provider", "project", "member", "key", "client", "region"].map(breakdownTitle)).toEqual([
      "Models",
      "Providers",
      "Projects",
      "Members",
      "Keys",
      "Apps",
      "region",
    ]);
  });
});

describe("shared rows", () => {
  it("are named by what they are", () => {
    expect(rowLabel("key", row({ key: "playground" }))).toBe("Playground");
    expect(rowLabel("key", row({ key: null, number: 2 }))).toBe("Key 2");
    expect(rowLabel("key", row({ key: "source", number: 4 }))).toBe("Source 4");
    expect(rowLabel("project", row({ key: null, number: 3 }))).toBe("Project 3");
    expect(rowLabel("client", row({ key: "" }))).toBe("No user agent");
    expect(rowLabel("model", row({ key: null }))).toBe("Unknown");
  });

  it("add costs of one provider up without drifting", () => {
    const route = (key: string, cost: string | null) => row({ key, cost });
    const v = view({
      breakdowns: [{ by: "route", rows: [route("a:b:openai", "0.1"), route("c:b:openai", "0.2"), route("a:b:x", null), route("c:b:x", null)] }],
    });
    expect(breakdownsOf(v)[0]?.rows.map((r) => [r.key, r.cost, r.requests])).toEqual([
      ["openai", "0.3", 240],
      ["x", null, 240],
    ]);
  });

  it("names every provider and model a limit holds for", async () => {
    signedOut();
    const limit = {
      level: "project",
      name: null,
      number: null,
      kind: "request_rate",
      model: null,
      providers: ["groq"],
      models: ["openai/gpt-5.4-mini", "anthropic/claude-haiku-5-5"],
      period: "minute",
      amount: "60",
      currency: null,
      used: "6",
      hard: true,
      resets_at: null,
    };
    on("GET", "share/:token", view({ kind: "budget", breakdowns: [], days: [], previous_days: [], limits: [limit] }));
    await renderApp(`/share/${TOKEN}`);
    expect(await screen.findByText(/groq, openai\/gpt-5\.4-mini,? and anthropic\/claude-haiku-5-5/)).toBeInTheDocument();
  });

  it("forecast a day or month budget at its pace, and nothing else", () => {
    const budget = { level: "project", kind: "spend_budget", model: null, amount: "50", hard: true, name: null, number: null };
    const now = Date.parse("2026-10-16T00:00:00Z");
    const ahead = (l: object, at = now) => paceOf({ ...budget, ...l } as SharedLimit, at)?.ahead;
    expect(ahead({ period: "month", used: "15", resets_at: "2026-11-01T00:00:00Z" })).toBeCloseTo(31);
    expect(ahead({ period: "day", used: "1", resets_at: "2026-10-16T12:00:00Z" })).toBeCloseTo(2);
    expect(ahead({ period: "total", used: "1", resets_at: null })).toBeUndefined();
    expect(ahead({ period: "month", used: null, resets_at: "2026-11-01T00:00:00Z" })).toBeUndefined();
    // A page kept open past the window's end knows nothing about the next one.
    expect(ahead({ period: "day", used: "1", resets_at: "2026-10-15T23:59:00Z" })).toBeUndefined();
    // A window that starts in a zone's daylight-saving week is as long as it really is.
    const week = { period: "week", used: "10", window_start: "2026-10-23T22:00:00Z", resets_at: "2026-10-30T23:00:00Z" };
    expect(ahead(week, Date.parse("2026-10-27T10:30:00Z"))).toBeCloseTo(20);
    expect(ahead({ ...week, window_start: undefined })).toBeUndefined();
  });

  it("say when a budget is used up, and only where that is before it starts anew", () => {
    const zone = process.env["TZ"];
    process.env["TZ"] = "UTC";
    onTestFinished(() => {
      if (zone === undefined) delete process.env["TZ"];
      else process.env["TZ"] = zone;
    });
    const now = Date.parse("2026-10-16T00:00:00Z");
    const l = (more: object) =>
      ({
        level: "project",
        kind: "spend_budget",
        model: null,
        amount: "50",
        currency: "USD",
        hard: true,
        name: null,
        number: null,
        period: "month",
        resets_at: "2026-11-01T00:00:00Z",
        ...more,
      }) as SharedLimit;
    expect(outlook(l({ used: "40" }), now)).toBe("Used up at this pace: 19 October");
    expect(outlook(l({ used: "10" }), now)).toBe("Heading for $20.67 at this pace");
    expect(outlook(l({ used: "50" }), now)).toBe("Used up; requests stop until 1 November");
    expect(outlook(l({ used: "50", period: "day", resets_at: "2026-10-16T22:00:00Z" }), now, "Europe/Berlin")).toBe("Used up; requests stop until 00:00 CEST");
    expect(outlook(l({ used: "50" }), now, "UTC")).toBe("Used up; requests stop until 1 November");
    expect(outlook(l({ used: "50", period: "total", resets_at: null }), now)).toBe("Used up; requests stop");
    expect(outlook(l({ used: "51.2", hard: false }), now)).toBe("Over by $1.20; requests go on");
    expect(outlook(l({ used: "50", hard: false }), now)).toBe("Used up; requests go on");
    expect(outlook(l({ kind: "request_rate", period: "minute", used: null, resets_at: null }), now)).toBe("Requests stop once it's used up");
    expect(outlook(l({ kind: "request_rate", period: "minute", used: null, resets_at: null, hard: false }), now)).toBe("Only alerts once it's used up");
  });

  it("stand in a snapshot as they were when it was taken, in amber when near their end and red past it", async () => {
    const l = (used: string, more = {}) =>
      ({
        level: "project",
        kind: "spend_budget",
        model: null,
        amount: "50",
        currency: "USD",
        hard: true,
        name: null,
        number: null,
        used,
        period: "day",
        resets_at: "2026-10-15T00:00:00Z",
        ...more,
      }) as SharedLimit;
    await opened(view({ kind: "budget", live: false, limits: [l("45"), l("60"), l("0"), l("0", { amount: "0" })] }));
    // Counted at 09:30, whatever time it is now.
    expect(screen.getAllByText("Heading for $0.00 at this pace")).toHaveLength(1);
    const at = new Date("2026-10-14T10:33:20Z").toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
    expect(screen.getAllByText(`Used up at this pace: ${at}`).length).toBeGreaterThan(0);
    expect(screen.getAllByRole("meter").map((m) => m.parentElement?.querySelector<SVGElement>("[data-tone]")?.dataset.tone)).toEqual([
      "over",
      "near",
      "fine",
      "fine",
    ]);
  });

  it("lead with the project's budget, else with the one closest to its end", () => {
    const l = (level: string, used: string | null, kind = "spend_budget") => ({ level, used, kind, amount: "10", period: "month" }) as SharedLimit;
    const [near, own, far] = [l("key", "9"), l("project", "1"), l("member", "2")];
    expect(leadOf([near, far, own])).toBe(own);
    expect(leadOf([far, near])).toBe(near);
    expect(leadOf([l("project", null), l("project", "5", "request_rate")])).toBeUndefined();
  });
});
