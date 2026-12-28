import { describe, expect, it, vi } from "vitest";
import { screen, within } from "@testing-library/react";
import { signedOut } from "~/test/fixtures";
import { sharedRow as row, sharedView as view } from "~/test/fixtures/share";
import { apiError, on, requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { atFixtureTime } from "~/test/clock";
import { applyLanguage } from "~/test/language";
import { renderApp } from "~/test/render";
import { moneyIn } from "~/format/currency";
import { forecast } from "./shared-body";
import { EXPIRED, REVOKED } from "./shared-page";
import { asShown, breakdownTitle, breakdownsOf, changeOf, changeWords, csvName, csvOf, periodWords, providerNames, rowLabel, standsOut } from "./shared-view";

const TOKEN = "9fQ2kX7mVb3pL8rT1wZ5yH4uJ6sD0gA2cE7nM1qR3tU";

async function opened(v = view(), locale: "en" | "zh-CN" = "en") {
  signedOut();
  on("GET", "share/:token", v);
  const { user } = await renderApp(`/share/${TOKEN}`, { locale });
  await screen.findByRole("heading", { level: 1 });
  return user;
}

describe("a shared link's page", () => {
  it("says who shares, what, for which days and how fresh, to someone without an account", async () => {
    await opened();
    expect(screen.getByRole("heading", { name: "Checkout usage", level: 1 })).toBeInTheDocument();
    expect(screen.getByText("Northwind Labs")).toBeInTheDocument();
    expect(document.querySelector(`img[src="/platform/v1/share/${TOKEN}/picture"]`)).toBeInTheDocument();
    expect(screen.getByText("Checkout assistant · 13 October to 14 October 2026")).toBeInTheDocument();
    expect(screen.getByText(/^As of 14 Oct 2026/)).toHaveTextContent("Up to date whenever it's opened");
    expect(screen.getByText("You can view this page until 13 Nov 2026.")).toBeInTheDocument();
    expect(screen.getByRole("link", { name: /^Made with Kaeso/ })).toHaveAttribute("href", "https://kaeso.app");
    expect(requests("GET", "share/:token").map((r) => r.path)).toEqual([`/platform/v1/share/${TOKEN}`]);
  });

  it("leads with two figures and explains the one it draws; without costs none is named", async () => {
    const user = await opened();
    expect(screen.getByText("200")).toBeInTheDocument();
    expect(screen.queryByText("Cost")).not.toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Requests", selected: true })).toBeInTheDocument();
    expect(screen.getByText("A request is one question an app or a person sends to a model.")).toBeInTheDocument();
    for (const [tab, words] of [
      ["Tokens", "Models read and write text in tokens, pieces of about four letters."],
      ["Error rate", "The share of requests that failed."],
      ["Cache hit", "The share of the text sent that models had read before, which costs less."],
    ] as const) {
      await user.click(screen.getByRole("tab", { name: tab }));
      expect(await screen.findByText(words)).toBeInTheDocument();
    }
  });

  it("shows costs in the organization's currency, never in dollars, and leads with them", async () => {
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
    expect(screen.getByRole("tab", { name: "Cost", selected: true })).toBeInTheDocument();
    expect(document.body).not.toHaveTextContent("$");
  });

  it("names models by their names, adds routes up by provider and numbers hidden members", async () => {
    await opened();
    expect(screen.getByText("GPT-5.4 mini")).toBeInTheDocument();
    expect(screen.queryByText("gpt-5.4-mini")).not.toBeInTheDocument();
    expect(screen.getByText("house-model")).toBeInTheDocument();
    const providers = screen.getByRole("region", { name: "Providers" });
    expect(
      within(providers)
        .getAllByRole("listitem")
        .map((li) => li.textContent),
    ).toEqual([expect.stringMatching(/^OpenAI.*150$/), expect.stringMatching(/^acme.*50$/)]);
    expect(screen.getByText("Member 1")).toBeInTheDocument();
    expect(screen.getByText("Ada Okafor")).toBeInTheDocument();
  });

  it("lists five rows of a long breakdown and the rest on a press", async () => {
    const rows = ["a", "b", "c", "d", "e", "f"].map((m, i) => row({ key: null, name: `Project ${m}`, requests: 60 - i }));
    const user = await opened(view({ breakdowns: [{ by: "project", rows }] }));
    expect(screen.queryByText("Project f")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Show all 6" }));
    expect(screen.getByText("Project f")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Show fewer" }));
    expect(screen.queryByText("Project f")).not.toBeInTheDocument();
  });

  it("shows the days as a table and as a chart again", async () => {
    const user = await opened();
    await user.click(screen.getByRole("button", { name: "View as table" }));
    await user.click(await screen.findByRole("button", { name: "View as chart" }));
    expect(await screen.findByRole("button", { name: "View as table" })).toBeInTheDocument();
  });

  it("says that fixed numbers stay, and leaves out what the link hides", async () => {
    await opened(view({ live: false, expires_at: null, made_with_kaeso: false, organization: "", project: null }));
    expect(screen.getByText(/^As of 14 Oct 2026/)).toHaveTextContent("These numbers no longer change");
    expect(screen.queryByText("Northwind Labs")).not.toBeInTheDocument();
    expect(screen.queryByText(/You can view this page/)).not.toBeInTheDocument();
    expect(screen.queryByRole("link", { name: /^Made with Kaeso/ })).not.toBeInTheDocument();
  });

  it("says when nothing was used", async () => {
    await opened(view({ days: [], previous_days: [], breakdowns: [{ by: "model", rows: [] }] }));
    expect(screen.getByText("Nothing was used in this period.")).toBeInTheDocument();
    expect(screen.queryByRole("tablist")).not.toBeInTheDocument();
  });

  it("saves its rows as CSV and prints in light, whatever the reader's theme", async () => {
    const user = await opened();
    const saved: string[] = [];
    vi.spyOn(URL, "createObjectURL").mockReturnValue("blob:x");
    vi.spyOn(URL, "revokeObjectURL").mockReturnValue();
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
      saved.push(this.download);
    });
    await user.click(screen.getByRole("button", { name: "CSV" }));
    expect(saved).toEqual(["checkout-usage-2026-10-13-2026-10-14.csv"]);
    const themes: (string | null)[] = [];
    vi.stubGlobal("print", () => {
      window.dispatchEvent(new Event("beforeprint"));
      themes.push(screen.getByRole("main").getAttribute("data-theme"));
      window.dispatchEvent(new Event("afterprint"));
      themes.push(screen.getByRole("main").getAttribute("data-theme"));
    });
    await user.click(screen.getByRole("button", { name: "Print" }));
    expect(themes).toEqual(["light", null]);
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("counts apps, and tool calls where the link charts them", async () => {
    await opened(view({ metric: "tools", days: [row({ tool_calls: 7 })], breakdowns: [{ by: "client", rows: [row({ key: "claude-code", tool_calls: 7 })] }] }));
    expect(screen.getByRole("tab", { name: "Tool calls", selected: true })).toBeInTheDocument();
    expect(screen.getByText("How often a model used a tool, such as a search.")).toBeInTheDocument();
    expect(within(screen.getByRole("region", { name: "Apps" })).getByText(/Claude Code/)).toBeInTheDocument();
  });

  it("draws requests where it is asked for a figure it doesn't have", async () => {
    await opened(view({ metric: "joy" }));
    expect(screen.getByRole("tab", { name: "Requests", selected: true })).toBeInTheDocument();
  });

  it("says when its link was made where a gateway from before tells no more", async () => {
    await opened(view({ as_of: undefined as never }));
    expect(screen.getByText(/^As of 14 Oct 2026/)).toBeInTheDocument();
  });

  it("puts no space between two sentences in Chinese", async () => {
    const days = Array.from({ length: 4 }, (_, i) => row({ key: `2026-10-0${i + 1}`, requests: i === 2 ? 400 : 100 }));
    await opened(
      view({
        from: "2026-10-01",
        to: "2026-10-04",
        days,
        breakdowns: [{ by: "project", rows: [row({ key: null, name: "Checkout", requests: 525 }), row({ key: null, name: "Search", requests: 175 })] }],
      }),
      "zh-CN",
    );
    expect(screen.getByText(/400 次请求。Checkout/)).toBeInTheDocument();
  });

  it("names its two buttons for screen readers where a phone shows their icons alone", async () => {
    asPhone();
    await opened();
    expect(screen.getByRole("button", { name: "Download as CSV" })).toHaveTextContent("");
    expect(screen.getByRole("button", { name: "Print or save as PDF" })).toHaveTextContent("");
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

    expect(await screen.findByText("€12.10 of €40.00")).toBeInTheDocument();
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

      expect(await screen.findByText("The project · Spend budget")).toBeInTheDocument();
      expect(screen.getByText("$12.50 of $50.00")).toBeInTheDocument();
      expect(screen.getByText("Member 1 · Request rate")).toBeInTheDocument();
      expect(screen.getByText("6 of 60")).toBeInTheDocument();
      expect(screen.getByText("checkout-web · Token budget")).toBeInTheDocument();
      expect(screen.getByText("Only alerts once it's used up")).toBeInTheDocument();
      expect(screen.getByText("Key 2 · Token budget")).toBeInTheDocument();
      expect(screen.getByText("10.6M of 100M")).toHaveAttribute("aria-hidden", "true");
      expect(screen.getByText("10,624,184 of 100,000,000")).toBeInTheDocument();
      expect(screen.getAllByRole("meter").map((m) => m.getAttribute("aria-valuetext"))).toContain("10,624,184 of 100,000,000");
      expect(screen.getByText("Heading for 21.2M at this pace")).toBeInTheDocument();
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
    on("GET", "share/:token", apiError(403, "permission_denied", "This organization requires two-factor authentication; set it up, then sign in again."));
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
  const hide = { costs: false, members: false, keys: false, projects: false, organization: false };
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
  const usd = moneyIn("USD");
  const days = (n: number, of: (i: number) => object) =>
    Array.from({ length: n }, (_, i) => row({ key: `2026-10-${String(i + 1).padStart(2, "0")}`, ...of(i) }));

  it("names a period without a year said twice", () => {
    expect(periodWords({ from: "2026-10-14", to: "2026-10-14" })).toBe("14 October 2026");
    expect(periodWords({ from: "2026-10-01", to: "2026-10-14" })).toBe("1 October to 14 October 2026");
    expect(periodWords({ from: "2025-12-20", to: "2026-01-05" })).toBe("20 December 2025 to 5 January 2026");
  });

  it("puts the year first in Chinese", async () => {
    await applyLanguage("zh-CN");
    expect(periodWords({ from: "2026-10-01", to: "2026-10-14" })).toBe("2026年10月1日 至 10月14日");
    expect(periodWords({ from: "2025-12-20", to: "2026-01-05" })).toBe("2025年12月20日 至 2026年1月5日");
    await applyLanguage("en");
  });

  it("tells the busiest day and the largest part, and nothing where nothing stands out", () => {
    const v = view({
      from: "2026-10-01",
      to: "2026-10-04",
      days: days(4, (i) => ({ requests: i === 2 ? 400 : 100, cost: i === 1 ? "9" : "1" })),
      breakdowns: [
        { by: "project", rows: [row({ key: null, name: "Checkout", requests: 525, cost: "3" }), row({ key: null, name: "Search", requests: 175, cost: "9" })] },
      ],
    });
    expect(standsOut(v, usd)).toEqual(["The busiest day was Saturday 3 October, with 400 requests.", "Checkout accounts for 75% of all requests."]);
    expect(standsOut({ ...v, costs: true }, usd)).toEqual(["The most was spent on Friday 2 October: $9.00.", "Search accounts for 75% of the cost."]);
    expect(standsOut(view({ from: "2026-10-01", to: "2026-10-04", days: days(4, () => ({ requests: 100 })), breakdowns: [] }), usd)).toEqual([]);
    expect(standsOut(view({ days: [] }), usd)).toEqual([]);
  });

  it("says a change as more or less, once there is enough to compare", () => {
    const v = view({
      from: "2026-10-03",
      to: "2026-10-04",
      live: false,
      days: days(4, () => ({ requests: 150 })).slice(2),
      previous_days: days(2, () => ({ requests: 100 })),
    });
    expect(changeOf(v, "requests")).toBeCloseTo(0.5);
    expect(changeWords("requests", 0.5, 2)).toBe("50% more than the 2 days before");
    expect(changeWords("requests", -0.034, 1)).toBe("3.4% less than the day before");
    expect(changeOf(view(), "requests")).toBeUndefined();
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
    expect(forecast({ ...budget, period: "month", used: "15", resets_at: "2026-11-01T00:00:00Z" }, now)).toBeCloseTo(31);
    expect(forecast({ ...budget, period: "day", used: "1", resets_at: "2026-10-16T12:00:00Z" }, Date.parse("2026-10-16T00:00:00Z"))).toBeCloseTo(2);
    expect(forecast({ ...budget, period: "total", used: "1", resets_at: null }, now)).toBeUndefined();
    expect(forecast({ ...budget, period: "month", used: null, resets_at: "2026-11-01T00:00:00Z" }, now)).toBeUndefined();
    // A page kept open past the window's end knows nothing about the next one.
    expect(forecast({ ...budget, period: "day", used: "1", resets_at: "2026-10-15T23:59:00Z" }, now)).toBeUndefined();
    // A window that starts in a zone's daylight-saving week is as long as it really is.
    expect(
      forecast(
        { ...budget, period: "week", used: "10", window_start: "2026-10-23T22:00:00Z", resets_at: "2026-10-30T23:00:00Z" },
        Date.parse("2026-10-27T10:30:00Z"),
      ),
    ).toBeCloseTo(20);
    expect(forecast({ ...budget, period: "week", used: "10", resets_at: "2026-10-30T23:00:00Z" }, now)).toBeUndefined();
  });
});
