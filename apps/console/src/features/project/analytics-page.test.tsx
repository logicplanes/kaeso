import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, onTestFinished, vi } from "vitest";
import type { UsageRow } from "~/api/generated/types";
import { exchangeRates, myMembership, providers, signedIn, whoAmI, without } from "~/test/fixtures";
import { apiKey, catalogueModel, externalSource, listed, projectData, projectMember, projectPath, serviceAccount, usageRow } from "~/test/fixtures/project";
import { apiError, on, page, requests } from "~/test/network";
import { chosenFigure } from "~/test/charted";
import { renderApp } from "~/test/render";

const USAGE = "orgs/:org/projects/:project/usage";
const PERIOD = "from=2026-10-01&to=2026-10-14";
/** The table of a view: the breakdown's, or that of a tab of its own. */
async function breakdown(name = "Breakdown") {
  const tab = await screen.findByRole("tab", { name });
  if (tab.getAttribute("aria-selected") !== "true") fireEvent.click(tab);
  return screen.findByLabelText(name === "Breakdown" ? "Usage breakdown" : `${name} in the period`, { selector: "[role=grid], [role=table]" });
}
const bodyRows = (table: HTMLElement) => within(table).getAllByRole("row").slice(1);
const headersOf = (table: HTMLElement) => within(table).getAllByRole("columnheader");
const cellUnder = (table: HTMLElement, header: string, row: HTMLElement | undefined) =>
  within(row as HTMLElement).getAllByRole("gridcell")[headersOf(table).findIndex((h) => h.textContent === header)] as HTMLElement;

function usage(by: Partial<Record<string, UsageRow[] | Response>> = {}): void {
  on("GET", `${USAGE}/span`, { first_day: "2026-09-01", last_day: "2026-10-14" });
  on("GET", USAGE, ({ query }: { query: URLSearchParams }) => {
    const rows = by[query.get("group_by") ?? "day"] ?? [];
    return rows instanceof Response ? rows : { data: rows };
  });
}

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

describe("AnalyticsPage", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("keeps requests and cost beside the model on a phone", async () => {
    onPhone();
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({ model: [usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 120, errors: 0, cost: "2.5" })] });
    await renderApp(projectPath(`analytics/models?${PERIOD}`));

    const table = await breakdown("Models");
    await waitFor(() => expect(bodyRows(table)).toHaveLength(1));
    expect(
      within(table)
        .getAllByRole("columnheader")
        .map((h) => h.textContent),
    ).toEqual(["Models", "Requests", "Cost"]);
    expect(bodyRows(table)[0]).toHaveTextContent("$2.50");
  });

  it.each([
    ["tokens", ["Models", "Tokens", "Cost"]],
    ["errors", ["Models", "Failed", "Cost"]],
  ])("shows on a phone the %s its rows are ranked by", async (metric, headers) => {
    onPhone();
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({ model: [usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 120, errors: 4, cost: "2.5" })] });
    await renderApp(projectPath(`analytics/models?${PERIOD}&metric=${metric}`));

    const table = await breakdown("Models");
    await waitFor(() => expect(bodyRows(table)).toHaveLength(1));
    expect(
      within(table)
        .getAllByRole("columnheader")
        .map((h) => h.textContent),
    ).toEqual(headers);
    expect(within(table).getByText("Claude Sonnet 4.5")).toHaveClass("line-clamp-2");
    expect(within(table).queryByText("claude-sonnet-4-5")).toBeNull();
  });

  it("gives the model the room the number columns leave, each wide enough for its header and its widest usual value", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({ model: [usageRow({ key: "anthropic/claude-sonnet-4-5" })] });
    await renderApp(projectPath(`analytics/models?${PERIOD}`));

    const header = within(await breakdown("Models")).getAllByRole("row")[0] as HTMLElement;
    expect(header.style.gridTemplateColumns).toBe("minmax(240px, 1fr) 104px 104px 80px 96px 112px 96px 112px 104px 120px 112px 200px");
  });

  it("shows the provider icon for a server that runs Docker Model Runner, never Docker's symbol", async () => {
    signedIn();
    projectData({ models: [catalogueModel({ provider: "build-02", model_id: "ai/gemma4" })] });
    const [first] = providers;
    if (!first) throw new Error("the fixtures list providers");
    on("GET", "orgs/:org/providers", {
      data: [...providers, { ...first, id: "build-02", name: "Build server", custom: true, server: "docker_model_runner" }],
    });
    usage({ model: [usageRow({ key: "build-02/ai/gemma4" })] });
    await renderApp(projectPath(`analytics/models?${PERIOD}`));
    const table = await breakdown("Models");
    await waitFor(() => expect(bodyRows(table)[0]).toHaveTextContent("ai/gemma4"));
    const tile = within(bodyRows(table)[0] as HTMLElement).getByRole("img", { name: /Build server$/ });
    await waitFor(() => expect(tile.querySelectorAll("svg")).toHaveLength(1));
    expect(document.querySelector('img[src*="/brands/docker"]')).toBeNull();
  });

  it("widens the number columns for German headers and values", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({ model: [usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 2057, input_tokens: 4_500_000, output_tokens: 10_000 })] });
    await renderApp(projectPath(`analytics/models?${PERIOD}`), { locale: "de" });

    const table = await screen.findByRole("grid", { name: "Modelle im Zeitraum" });
    await waitFor(() => expect(bodyRows(table)[0]).toHaveTextContent("4,51 Mio."));
    const header = within(table).getAllByRole("row")[0] as HTMLElement;
    expect(header.style.gridTemplateColumns).toBe("minmax(240px, 1fr) 104px 104px 88px 96px 120px 104px 112px 128px 120px 112px 200px");
  });

  it("keeps the cost column's room for a count of requests without a price, whether a row has one or not", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({ model: [usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 12, cost: "2.5", unpriced: 3 })] });
    await renderApp(projectPath(`analytics/models?${PERIOD}`));

    const header = within(await breakdown("Models")).getAllByRole("row")[0] as HTMLElement;
    expect(header.style.gridTemplateColumns).toBe("minmax(240px, 1fr) 104px 104px 80px 96px 112px 96px 112px 104px 120px 112px 200px");
  });

  it("keeps the requests beside the count of requests without a price on a phone", async () => {
    onPhone();
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({ model: [usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 12, cost: "2.5", unpriced: 3 })] });
    await renderApp(projectPath(`analytics/models?${PERIOD}`));

    const table = await breakdown("Models");
    await waitFor(() => expect(bodyRows(table)).toHaveLength(1));
    expect(
      within(table)
        .getAllByRole("columnheader")
        .map((h) => h.textContent),
    ).toEqual(["Models", "Requests", "Cost"]);
    expect(bodyRows(table)[0]).toHaveTextContent("+3 unknown");
    expect(screen.getByRole("button", { name: "Download CSV" })).toBeEnabled();
  });

  it("leads with the period's figures and the largest routes in the one chosen, which the table follows", async () => {
    signedIn();
    projectData();
    const rows: Record<string, UsageRow[]> = {
      day: [usageRow({ key: "2026-10-13", requests: 160, errors: 8, cost: "9.5", converted_cost: "9.5" })],
      route: [
        usageRow({ key: "openai_chat:openai_chat:openai", requests: 40, errors: 8, cost: "7", converted_cost: "7" }),
        usageRow({ key: "openai_responses:anthropic_messages:anthropic", requests: 120, errors: 0, cost: "2.5", converted_cost: "2.5" }),
      ],
    };
    on("GET", `${USAGE}/span`, { first_day: "2026-09-01", last_day: "2026-10-14" });
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) => {
      const by = query.get("group_by") ?? "day";
      if (query.get("from") !== "2026-10-01")
        return { data: by === "route" ? [usageRow({ key: "openai_chat:openai_chat:openai", requests: 100, errors: 5 })] : [] };
      return { data: rows[by] ?? [] };
    });
    const { user, router } = await renderApp(projectPath(`analytics/breakdown?${PERIOD}&by=route`));
    const table = await breakdown();
    const items = async (name: string) => within(await screen.findByRole("list", { name })).findAllByRole("listitem");

    await waitFor(async () => expect((await items("Requests by route"))[1]).toHaveTextContent(/Chat → Chat.*25%↓60%40$/));
    expect((await items("Requests by route"))[0]).toHaveTextContent(/Responses → Messages.*75%New120$/);
    expect(bodyRows(table)[0]).toHaveTextContent("Responses");

    await user.click(screen.getByRole("tab", { name: /^Cost(?! and)/ }));
    expect(screen.getByText("$9.50")).toBeInTheDocument();
    expect((await items("Cost by route"))[0]).toHaveTextContent("Chat → Chat");
    expect(bodyRows(table)[0]).toHaveTextContent("Chat");

    await user.click(screen.getByRole("tab", { name: /^Error rate/ }));
    const failed = await items("Failed requests by route");
    expect(failed).toHaveLength(1);
    await user.click(within(failed[0] as HTMLElement).getByRole("link"));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")));
    expect(router.state.location.search).toMatchObject({ ingress: "openai_chat", egress: "openai_chat", provider: "openai" });
    expect(router.state.location.searchStr).toContain("failed=true");
  });

  it("shows the days without a second chart, newest first until a figure is chosen, and keeps the figure when the grouping changes", async () => {
    signedIn();
    projectData();
    usage({
      day: [
        usageRow({ key: "2026-10-12", requests: 9, input_tokens: 10, output_tokens: 0 }),
        usageRow({ key: "2026-10-13", requests: 4, input_tokens: 500, output_tokens: 0 }),
        usageRow({ key: "2026-10-14", requests: 6, input_tokens: 70, output_tokens: 0 }),
      ],
      route: [usageRow({ key: "openai_chat:anthropic_messages:anthropic" }), usageRow({ key: "", requests: 1 })],
    });
    const { user } = await renderApp(projectPath(`analytics/breakdown?${PERIOD}`));
    const table = await breakdown();
    const days = () => bodyRows(table).map((r) => /\d+ Oct/.exec(r.textContent ?? "")?.[0]);
    await waitFor(() => expect(days()).toEqual(["14 Oct", "13 Oct", "12 Oct"]));
    expect(screen.queryByRole("figure")).not.toBeInTheDocument();
    expect(document.getElementById(screen.getByRole("tab", { name: /^Tokens/ }).getAttribute("aria-controls") ?? "")).toContainElement(table);
    await user.click(screen.getByRole("tab", { name: /^Tokens/ }));
    expect(days()).toEqual(["13 Oct", "14 Oct", "12 Oct"]);
    expect(within(table).getByRole("columnheader", { name: /Tokens/ })).toHaveAttribute("aria-sort", "descending");
    // By their name, the days stand in order again.
    await user.click(within(table).getByRole("button", { name: "Day" }));
    expect([days().join(), days().reverse().join()]).toContain("14 Oct,13 Oct,12 Oct");

    await user.click(screen.getByRole("radio", { name: "By route" }));
    await waitFor(() => expect(screen.getByRole("list", { name: "Tokens by route" })).toHaveTextContent("Chat → Messages"));
    const list = screen.getByRole("list", { name: "Tokens by route" });
    expect(within(list).getByText("Route not recorded").closest("button")).toBeNull();
    expect(within(list).getByRole("link")).toHaveTextContent("Chat → Messages");
  });

  it("ranks rows that tie on the metric as the table does, by their requests", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({
      model: [
        usageRow({ key: "openai/tie-small", requests: 10, cost: "2", converted_cost: "2" }),
        usageRow({ key: "openai/tie-large", requests: 90, cost: "2", converted_cost: "2" }),
      ],
    });
    await renderApp(projectPath(`analytics/models?${PERIOD}&metric=cost`));
    const table = await breakdown("Models");
    await waitFor(() => expect(within(screen.getByRole("list", { name: "Share of cost" })).getAllByRole("listitem")[0]).toHaveTextContent("tie-large"));
    expect(bodyRows(table)[0]).toHaveTextContent("tie-large");
  });

  it("falls back to requests when the address asks for a cost the person can't see", async () => {
    signedIn({ projectRights: without("costs.view") });
    projectData();
    usage({ route: [usageRow({ key: "openai_images::", requests: 2 }), usageRow({ key: "new_format:new_format:openai", requests: 1 })] });
    await renderApp(projectPath(`analytics/breakdown?${PERIOD}&by=route&metric=cost`));
    await waitFor(() => expect(screen.getByRole("list", { name: "Requests by route" })).toHaveTextContent("Images"));
    expect(screen.getByRole("list", { name: "Requests by route" })).toHaveTextContent("new_format");
    expect(screen.queryByRole("tab", { name: /^Cost(?! and)/ })).not.toBeInTheDocument();
  });

  it("groups from a menu on a phone, where six segments would scroll out of sight", async () => {
    onPhone();
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({ day: [usageRow({ key: "2026-10-13" })], route: [usageRow({ key: "openai_images::", requests: 10 })] });
    const { user, router } = await renderApp(projectPath(`analytics?${PERIOD}`));

    await breakdown();
    expect(screen.queryByRole("radiogroup", { name: "Group by" })).not.toBeInTheDocument();
    const menu = screen.getByRole("combobox", { name: "Group by" });
    expect(menu).toHaveTextContent("By day");
    await user.click(menu);
    await user.click(await screen.findByRole("option", { name: "By route" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ by: "route" }));
    expect(await within(await breakdown()).findByRole("columnheader", { name: "Route" })).toBeInTheDocument();
  });

  it("keeps the requests on a 320px phone beside a cost, in the breakdown and the Models view", async () => {
    onPhone(288);
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({
      day: [usageRow({ key: "2026-10-13", requests: 30, cost: "2.5" })],
      model: [usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 30, cost: "2.5", unpriced: 3 })],
    });
    const { router } = await renderApp(projectPath(`analytics?${PERIOD}`));
    const table = await breakdown();
    await waitFor(() => expect(bodyRows(table)).toHaveLength(1));
    expect(
      within(table)
        .getAllByRole("columnheader")
        .map((h) => h.textContent),
    ).toEqual(["Day", "Requests", "Cost"]);
    await router.navigate({ href: projectPath(`analytics/models?${PERIOD}`) });
    const models = await screen.findByRole("grid", { name: "Models in the period" });
    await waitFor(() => expect(bodyRows(models)[0]).toHaveTextContent("30"));
    expect(
      within(models)
        .getAllByRole("columnheader")
        .map((h) => h.textContent),
    ).toEqual(["Models", "Requests", "Cost"]);
  });

  it("keeps the requests on a 360px phone beside a cost with a second line", async () => {
    onPhone(312);
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({
      day: [usageRow({ key: "2026-10-13", requests: 12, cost: "2.5", unpriced: 3 })],
      key: [usageRow({ key: "key_web", requests: 12, cost: "2.5", unpriced: 3 })],
    });
    await renderApp(projectPath(`analytics?${PERIOD}`));
    const table = await breakdown();
    await waitFor(() => expect(bodyRows(table)).toHaveLength(1));
    expect(
      within(table)
        .getAllByRole("columnheader")
        .map((h) => h.textContent),
    ).toEqual(["Day", "Requests", "Cost"]);
  });

  it("keeps the requests in the Keys view on a 360px phone beside a cost with a second line", async () => {
    onPhone(312);
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({ key: [usageRow({ key: "key_web", requests: 12, cost: "2.5", unpriced: 3 })] });
    await renderApp(projectPath(`analytics/keys?${PERIOD}`));
    const keys = await screen.findByRole("grid", { name: "Keys in the period" });
    await waitFor(() => expect(bodyRows(keys)).toHaveLength(1));
    expect(
      within(keys)
        .getAllByRole("columnheader")
        .map((h) => h.textContent),
    ).toEqual(["Keys", "Requests", "Cost"]);
  });

  it("breaks usage down by model with names from the catalogue", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({
      day: [usageRow({ key: "2026-10-13" })],
      model: [
        usageRow({ key: "openai/gpt-5.4-mini", requests: 40, errors: 4, cost: null }),
        usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 120, errors: 0, cost: "2.5" }),
        usageRow({ key: "anthropic/", requests: 3, errors: 0, cost: "0.001" }),
      ],
    });
    await renderApp(projectPath(`analytics/models?${PERIOD}`));

    const table = await breakdown("Models");
    await waitFor(() => expect(bodyRows(table)).toHaveLength(3));
    const [first, second, third] = bodyRows(table);
    expect(first).toHaveTextContent("Claude Sonnet 4.5");
    expect(first).toHaveTextContent("120");
    expect(first).toHaveTextContent("$2.50");
    expect(second).toHaveTextContent("gpt-5.4-mini");
    expect(second).toHaveTextContent("—");
    expect(third).toHaveTextContent("No model");
    expect(third).toHaveTextContent("<$0.01");
    expect(within(table).getByRole("columnheader", { name: "Models" })).toBeInTheDocument();
    expect(within(table).getByRole("columnheader", { name: "Cost" })).toBeInTheDocument();
    expect(requests("GET", USAGE).map((r) => Object.fromEntries(r.query))).toContainEqual({ from: "2026-10-01", to: "2026-10-14", group_by: "model" });
  });

  it("breaks usage down by route with the share of the input read from the cache", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({
      route: [
        usageRow({ key: "anthropic_messages:anthropic_messages:anthropic", requests: 80, cache_hit_rate: 0.78 }),
        usageRow({ key: "openai_responses:anthropic_messages:anthropic", requests: 120, cache_hit_rate: 0 }),
        usageRow({ key: "::anthropic", requests: 5, cache_hit_rate: null }),
        usageRow({ key: "openai_embeddings:openai_embeddings:openai", requests: 3, input_tokens: 900, cache_hit_rate: null }),
      ],
    });
    await renderApp(projectPath(`analytics/breakdown?${PERIOD}&by=route`));

    const table = await breakdown();
    await waitFor(() => expect(bodyRows(table)).toHaveLength(4));
    const [first, second, third, fourth] = bodyRows(table);
    expect(first).toHaveTextContent("Responses→ Messages");
    expect(cellUnder(table, "Cache hit", first)).toHaveTextContent(/^0%$/);
    expect(second).toHaveTextContent("Messages→ Messages");
    expect(cellUnder(table, "Cache hit", second)).toHaveTextContent(/^78%$/);
    expect(third).toHaveTextContent("Route not recorded");
    expect(cellUnder(table, "Cache hit", third)).toHaveTextContent(/^—$/);
    expect(fourth).toHaveTextContent("Embeddings");
    expect(cellUnder(table, "Cache hit", fourth)).toHaveTextContent(/^—$/);
    expect(within(table).getByRole("columnheader", { name: "Route" })).toBeInTheDocument();
    expect(within(table).getByRole("columnheader", { name: "Cache hit" })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "By route" })).toBeChecked();
  });

  it.each([
    [916, ["Route", "Requests", "Change", "Error rate", "Tokens", "Cache hit", "Cost"]],
    [327, ["Route", "Requests", "Cache hit"]],
  ])("keeps the cache hit by route in a table %ipx wide, since it is what routes are read for", async (width, headers) => {
    onPhone(width);
    if (width > 639) vi.unstubAllGlobals();
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({ route: [usageRow({ key: "anthropic_messages:anthropic_messages:anthropic", requests: 80, cache_hit_rate: 0.78 })] });
    await renderApp(projectPath(`analytics/breakdown?${PERIOD}&by=route`));
    const table = await breakdown();
    await waitFor(() => expect(bodyRows(table)).toHaveLength(1));
    expect(headersOf(table).map((h) => h.textContent)).toEqual(headers);
    expect(cellUnder(table, "Cache hit", bodyRows(table)[0])).toHaveTextContent(/^78%$/);
  });

  it("names media routes and shows what they made, and a cost no price covers as unknown", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    const media = { images: 0, characters: 0, audio_ms: 0, videos: 0, video_ms: 0 };
    usage({
      route: [
        usageRow({ key: "openai_images:openai_images:openai", requests: 4, cost: "0.16", media: { ...media, images: 4 } }),
        usageRow({ key: "openai_videos:veo:gemini-agent-platform", requests: 2, cost: "0", unpriced: 2, media: { ...media, videos: 2, video_ms: 16000 } }),
        usageRow({ key: "elevenlabs:elevenlabs:elevenlabs", requests: 3, cost: "0.0008", unpriced: 1, media: { ...media, characters: 120, audio_ms: 2500 } }),
        usageRow({ key: "openai_chat:openai_chat:openai", requests: 5, cost: "0.01" }),
      ],
    });
    await renderApp(projectPath(`analytics/breakdown?${PERIOD}&by=route`));

    const table = await breakdown();
    await waitFor(() => expect(bodyRows(table)).toHaveLength(4));
    const rows = bodyRows(table);
    const row = (text: string) => rows.find((r) => r.textContent?.includes(text)) as HTMLElement;
    expect(row("Images→ Images")).toHaveTextContent("4 images");
    expect(row("Videos→ Veo")).toHaveTextContent("Unknown");
    expect(row("Videos→ Veo")).toHaveTextContent(/2 videos, 16/);
    expect(row("ElevenLabs→ ElevenLabs")).toHaveTextContent("+1 unknown");
    expect(within(row("ElevenLabs→ ElevenLabs")).getByLabelText("1 request unknown")).toBeInTheDocument();
    expect(row("ElevenLabs→ ElevenLabs")).toHaveTextContent(/120 characters · .+ of audio/);
    expect(within(table).getByRole("columnheader", { name: "Media" })).toBeInTheDocument();
    expect(row("Chat→ Chat")).toHaveTextContent("—");
  });

  it("tells a replaced key from its replacement in usage by key", async () => {
    signedIn();
    projectData({ keys: [apiKey({ replaced_by: "key_next" }), apiKey({ id: "key_next", rotated_from: "key_web" })] });
    usage({ key: [usageRow({ key: "key_next", requests: 10 }), usageRow({ key: "key_web", requests: 3 })] });
    await renderApp(projectPath(`analytics/keys?${PERIOD}`));

    const table = await breakdown("Keys");
    await waitFor(() =>
      expect(bodyRows(table).map((r) => r.textContent)).toEqual([expect.stringMatching(/^checkout-web\d/), expect.stringContaining("checkout-web (replaced)")]),
    );
  });

  it("names an identity provider token entry in usage by key", async () => {
    signedIn();
    projectData({ keys: [apiKey()] });
    on("GET", "orgs/:org/projects/:project/identity-provider-tokens", {
      issuer: "https://sso.example.com",
      items: [
        {
          id: "key_owui",
          name: "open-webui",
          issuer: "https://sso.example.com",
          audience: "https://api.example.com/kaeso",
          enabled: true,
          last_used_at: null,
          archived_at: null,
        },
      ],
    });
    usage({ key: [usageRow({ key: "key_owui", requests: 4 }), usageRow({ key: "key_web", requests: 2 })] });
    await renderApp(projectPath(`analytics/keys?${PERIOD}`));

    const table = await breakdown("Keys");
    await waitFor(() =>
      expect(bodyRows(table).map((r) => r.textContent)).toEqual([expect.stringMatching(/^open-webui\d/), expect.stringMatching(/^checkout-web\d/)]),
    );
  });

  it("breaks a period of up to 62 days down by client, from the hourly timeline", async () => {
    signedIn();
    projectData();
    usage({ day: [usageRow()] });
    const bucket = (key: string, requests: number) => ({
      start: "2026-10-03T10:00:00Z",
      key,
      requests,
      errors: 0,
      input_tokens: 10,
      output_tokens: 5,
      cache_read_tokens: 0,
      cache_write_tokens: 0,
      reasoning_tokens: 0,
      cost: "0.1",
      duration_p50_ms: 100,
      duration_p95_ms: 200,
      duration_max_ms: 300,
    });
    on("GET", `${USAGE}/timeline`, ({ query }: { query: URLSearchParams }) => ({
      data: query.get("group_by") === "client" ? [bucket("codex", 3), bucket("codex", 4), bucket("", 2)] : [],
    }));
    const { user, router } = await renderApp(projectPath(`analytics?${PERIOD}`));
    await breakdown();
    await user.click(screen.getByRole("radio", { name: "By client" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ by: "client" }));
    const table = await breakdown();
    await waitFor(() =>
      expect(bodyRows(table).map((r) => r.textContent)).toEqual([expect.stringContaining("Codex"), expect.stringContaining("No user agent")]),
    );
    expect(bodyRows(table)[0]).toHaveTextContent("7");
    expect(within(table).getByRole("columnheader", { name: "Client" })).toBeInTheDocument();
    const asked = requests("GET", `${USAGE}/timeline`).find((r) => r.query.get("group_by") === "client");
    expect(Object.fromEntries(asked?.query ?? [])).toMatchObject({ from: "2026-10-01T00:00:00Z", to: "2026-10-15T00:00:00Z", step: "hour" });

    const files: Blob[] = [];
    const created = vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    await user.click(screen.getByRole("button", { name: "Download CSV" }));
    const lines = (await (files[0] as Blob).text()).trimEnd().split("\r\n");
    expect(lines.slice(1).map((l) => l.split(",").slice(0, 2).join(","))).toEqual(["Codex,codex", "No user agent,"]);
    created.mockRestore();
    click.mockRestore();
    // Requests without a user agent name no client the log can filter by.
    await user.click(bodyRows(table)[1] as HTMLElement);
    expect(router.state.location.pathname).toBe(projectPath("analytics/breakdown"));
    await user.click(bodyRows(table)[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")));
    expect(router.state.location.search).toEqual({ from: "2026-10-01", to: "2026-10-14", client: "codex", utc: true });
  });

  it("ranks the five busiest clients and adds up the ones under them", async () => {
    signedIn();
    projectData();
    usage({ day: [usageRow()] });
    const bucket = (key: string, requests: number) => ({
      start: "2026-10-03T10:00:00Z",
      key,
      requests,
      errors: 0,
      input_tokens: 0,
      output_tokens: 0,
      cache_read_tokens: 0,
      cache_write_tokens: 0,
      reasoning_tokens: 0,
      cost: "0",
      duration_p50_ms: 100,
      duration_p95_ms: 200,
      duration_max_ms: 300,
    });
    const clients = [
      bucket("codex", 40),
      bucket("claude-code", 30),
      bucket("grok-build", 10),
      bucket("curl", 8),
      bucket("httpx", 6),
      bucket("n8n", 4),
      bucket("zed", 2),
    ];
    on("GET", `${USAGE}/timeline`, ({ query }: { query: URLSearchParams }) => ({ data: query.get("group_by") === "client" ? clients : [] }));
    await renderApp(projectPath(`analytics/breakdown?${PERIOD}&by=client`));
    const ranking = await screen.findByRole("list", { name: "Requests by client" });
    await waitFor(() => expect(within(ranking).getAllByRole("listitem")).toHaveLength(6));
    const rows = within(ranking).getAllByRole("listitem");
    expect(rows[2]).toHaveTextContent("Grok Build");
    expect(rows[5]).toHaveTextContent("2 more clients");
    expect(rows[5]).toHaveTextContent("6%");
  });

  it("says how many requests of the clients under the ranking failed together, and what share of theirs that is", async () => {
    signedIn();
    projectData();
    usage({ day: [usageRow()] });
    const bucket = (key: string, requests: number, errors: number) => ({
      start: "2026-10-03T10:00:00Z",
      key,
      requests,
      errors,
      input_tokens: 0,
      output_tokens: 0,
      cache_read_tokens: 0,
      cache_write_tokens: 0,
      reasoning_tokens: 0,
      cost: "0",
      duration_p50_ms: 100,
      duration_p95_ms: 200,
      duration_max_ms: 300,
    });
    const clients = [
      bucket("codex", 100, 40),
      bucket("claude-code", 100, 30),
      bucket("grok-build", 100, 20),
      bucket("curl", 100, 10),
      bucket("httpx", 100, 8),
      bucket("n8n", 20, 4),
      bucket("zed", 20, 2),
    ];
    on("GET", `${USAGE}/timeline`, ({ query }: { query: URLSearchParams }) => ({ data: query.get("group_by") === "client" ? clients : [] }));
    await renderApp(projectPath(`analytics/breakdown?${PERIOD}&by=client&metric=errors`));
    const more = await screen.findByText("2 more clients");
    const row = more.closest("li");
    expect(row).toHaveTextContent("6");
    expect(row).toHaveTextContent("15%");
  });

  it("breaks usage down by the repository and branch coding tools worked in, each a click from its requests", async () => {
    signedIn();
    projectData();
    usage({ day: [usageRow()] });
    const bucket = (key: string, requests: number) => ({
      start: "2026-10-03T10:00:00Z",
      key,
      requests,
      errors: 0,
      input_tokens: 10,
      output_tokens: 5,
      cache_read_tokens: 0,
      cache_write_tokens: 0,
      reasoning_tokens: 0,
      cost: "0.1",
      duration_p50_ms: 100,
      duration_p95_ms: 200,
      duration_max_ms: 300,
    });
    on("GET", `${USAGE}/timeline`, ({ query }: { query: URLSearchParams }) => ({
      data:
        query.get("group_by") === "repository"
          ? [bucket("git.example.com/acme/shop", 5), bucket("", 2)]
          : query.get("group_by") === "branch"
            ? [bucket("git.example.com/acme/shop:feat/totals", 4), bucket(":main", 1), bucket("", 1)]
            : [],
    }));
    const { user, router } = await renderApp(projectPath(`analytics?${PERIOD}`));
    await breakdown();
    await user.click(screen.getByRole("radio", { name: "By repository" }));
    let table = await breakdown();
    await waitFor(() =>
      expect(bodyRows(table).map((r) => r.textContent)).toEqual([expect.stringContaining("git.example.com/acme/shop"), expect.stringContaining("None named")]),
    );
    expect(within(table).getByRole("columnheader", { name: "Repository" })).toBeInTheDocument();
    // Requests that named no repository have none to filter by.
    await user.click(bodyRows(table)[1] as HTMLElement);
    expect(router.state.location.pathname).toBe(projectPath("analytics/breakdown"));
    await user.click(screen.getByRole("radio", { name: "By branch" }));
    await waitFor(() => expect(screen.getByRole("columnheader", { name: "Branch" })).toBeInTheDocument());
    table = await breakdown();
    await waitFor(() =>
      expect(bodyRows(table).map((r) => r.textContent)).toEqual([
        expect.stringMatching(/^feat\/totals\s*git\.example\.com\/acme\/shop/),
        expect.stringMatching(/^main/),
        expect.stringMatching(/^None named/),
      ]),
    );
    const files: Blob[] = [];
    const created = vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    await user.click(screen.getByRole("button", { name: "Download CSV" }));
    const lines = (await (files[0] as Blob).text()).trimEnd().split("\r\n");
    expect(lines.slice(1).map((l) => l.split(",")[0])).toEqual(["git.example.com/acme/shop · feat/totals", "main", "None named"]);
    created.mockRestore();
    click.mockRestore();
    await user.click(bodyRows(table)[2] as HTMLElement);
    expect(router.state.location.pathname).toBe(projectPath("analytics/breakdown"));
    await user.click(bodyRows(table)[1] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")));
    expect(router.state.location.search).toEqual({ from: "2026-10-01", to: "2026-10-14", branch: "main", utc: true });
    router.history.back();
    const again = await breakdown();
    await waitFor(() => expect(bodyRows(again)).toHaveLength(3));
    await user.click(bodyRows(again)[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")));
    expect(router.state.location.search).toEqual({
      from: "2026-10-01",
      to: "2026-10-14",
      repository: "git.example.com/acme/shop",
      branch: "feat/totals",
      utc: true,
    });
  });

  it("offers no client breakdown beyond 62 days, and shows the days instead", async () => {
    signedIn();
    projectData();
    usage({ week: [usageRow({ key: "2026-06-01" })] });
    await renderApp(projectPath("analytics?from=2026-06-03&to=2026-09-30&by=client"));
    await breakdown();
    expect(screen.queryByRole("radio", { name: "By client" })).not.toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "By week" })).toBeChecked();
  });

  it("names keys, sources, members and service accounts on the tabs, and groups the breakdown by day", async () => {
    signedIn();
    projectData({ keys: [apiKey()], members: [projectMember()], accounts: [serviceAccount()], sources: [externalSource()] });
    usage({
      day: [usageRow({ key: "2026-10-12", requests: 5 }), usageRow({ key: "2026-10-13", requests: 9 })],
      key: [
        usageRow({ key: "key_web", requests: 10 }),
        usageRow({ key: "playground", requests: 4 }),
        usageRow({ key: "source:src_claude", requests: 3 }),
        usageRow({ key: "source:src_gone", requests: 2 }),
        usageRow({ key: "key_gone", requests: 1 }),
      ],
      member: [
        usageRow({ key: "user:usr_grace", requests: 8 }),
        usageRow({ key: "service_account:sa_deploy", requests: 6 }),
        usageRow({ key: "user:usr_ada", requests: 2 }),
      ],
    });
    const { user, router } = await renderApp(projectPath(`analytics?${PERIOD}`));

    await breakdown();
    await user.click(screen.getByRole("tab", { name: "Keys" }));
    let table = await breakdown("Keys");
    await waitFor(() =>
      expect(bodyRows(table).map((r) => r.textContent)).toEqual([
        expect.stringContaining("checkout-web"),
        expect.stringContaining("Playground"),
        expect.stringContaining("Claude Code, Ada's laptop (source)"),
        expect.stringContaining("A source"),
        expect.stringContaining("key_gone"),
      ]),
    );
    expect(within(table).getByRole("columnheader", { name: "Keys" })).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: "Members" }));
    table = await breakdown("Members");
    await waitFor(() =>
      expect(bodyRows(table).map((r) => r.textContent)).toEqual([
        expect.stringContaining("Grace Hopper"),
        expect.stringContaining("ci-deploy (service account)"),
        expect.stringContaining("Ada Okafor (you)"),
      ]),
    );
    expect(within(table).getByRole("columnheader", { name: "Members" })).toBeInTheDocument();

    table = await breakdown();
    expect(router.state.location.search).toEqual({ from: "2026-10-01", to: "2026-10-14" });
    await waitFor(() => expect(bodyRows(table).map((r) => r.textContent)).toEqual([expect.stringContaining("13 Oct"), expect.stringContaining("12 Oct")]));
    expect(within(table).getByRole("columnheader", { name: "Day" })).toBeInTheDocument();
  });

  it("says when the period has no requests, and offers a retry when the rows fail", async () => {
    signedIn();
    projectData();
    let calls = 0;
    on("GET", `${USAGE}/span`, { first_day: null, last_day: null });
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) =>
      query.get("group_by") === "key" && query.get("from") === "2026-10-01" && ++calls === 1
        ? apiError(403, "permission_denied", "Usage by key is hidden.")
        : { data: [] },
    );
    const { user } = await renderApp(projectPath(`analytics/keys?${PERIOD}`));

    expect(await within(await breakdown("Keys")).findByText("Couldn't load these rows")).toBeInTheDocument();
    await user.click(within(await breakdown("Keys")).getByRole("button", { name: "Try again" }));
    expect(await within(await breakdown("Keys")).findByText("No requests in this period")).toBeInTheDocument();
  });

  it("sorts the numeric columns, an unknown cost last, and downloads the rows as shown", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({
      model: [
        usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 30, cost: "0.5" }),
        usageRow({ key: "openai/=gpt-x", requests: 20, cost: null, cache_hit_rate: 0.25 }),
        usageRow({ key: "openai/gpt-5.4-mini", requests: 10, cost: "2", errors: 3 }),
      ],
    });
    const { user } = await renderApp(projectPath(`analytics/models?${PERIOD}`));
    const table = await breakdown("Models");
    await waitFor(() => expect(bodyRows(table)).toHaveLength(3));
    const order = () => bodyRows(table).map((r) => (r.textContent?.includes("Sonnet") ? "sonnet" : r.textContent?.includes("mini") ? "mini" : "x"));
    await user.click(within(table).getByRole("button", { name: "Models" }));
    const byName =
      within(table)
        .getByRole("columnheader", { name: /Models/ })
        .getAttribute("aria-sort") === "ascending"
        ? ["x", "sonnet", "mini"]
        : ["mini", "sonnet", "x"];
    expect(order()).toEqual(byName);
    await user.click(within(table).getByRole("button", { name: "Models" }));
    expect(order()).toEqual([...byName].reverse());

    await user.click(within(table).getByRole("button", { name: "Cost" }));
    const cost = within(table).getByRole("columnheader", { name: /Cost/ });
    expect(order()).toEqual(cost.getAttribute("aria-sort") === "ascending" ? ["sonnet", "mini", "x"] : ["mini", "sonnet", "x"]);
    await user.click(within(table).getByRole("button", { name: "Cost" }));
    expect(order()).toEqual(cost.getAttribute("aria-sort") === "ascending" ? ["sonnet", "mini", "x"] : ["mini", "sonnet", "x"]);
    await user.click(within(table).getByRole("button", { name: "Failed" }));
    expect(order()[0] === "mini" || order()[2] === "mini").toBe(true);

    const files: Blob[] = [];
    const created = vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
      expect(this.download).toBe("usage-model-2026-10-01-2026-10-14.csv");
    });
    await user.click(within(table).getByRole("button", { name: "Cost" }));
    await user.click(screen.getByRole("button", { name: "Download CSV" }));
    const lines = (await (files[0] as Blob).text()).trimEnd().split("\r\n");
    // What stood in the file before keeps its place, for a sheet that reads it by position.
    expect(lines[0]).toBe("Models,Id,Requests,Failed,Tokens,Cache hit,Cost (USD),Change,Share,Error rate,Avg tokens,Avg cost");
    expect(lines.slice(1).map((l) => l.split(",")[1])).toEqual(
      order().map((o) => ({ sonnet: "anthropic/claude-sonnet-4-5", mini: "openai/gpt-5.4-mini", x: "openai/=gpt-x" })[o]),
    );
    // A name that starts like a formula stays text in a spreadsheet.
    expect(lines.find((l) => l.includes("gpt-x"))).toBe("'=gpt-x,openai/=gpt-x,20,0,1500,0.25,,,0.333333,0,75,");
    created.mockRestore();
    click.mockRestore();
  });

  it("downloads each grouping named as the table names it, without cost for someone who can't see it", async () => {
    signedIn({ projectRights: without("costs.view") });
    projectData({ keys: [apiKey()], members: [projectMember()], accounts: [serviceAccount()] });
    usage({
      day: [usageRow({ key: "2026-10-13", media: { images: 2, characters: 0, audio_ms: 0, videos: 0, video_ms: 0 } })],
      route: [
        usageRow({ key: "openai_chat:anthropic_messages:anthropic" }),
        usageRow({ key: "openai_images::", requests: 2 }),
        usageRow({ key: "", requests: 1 }),
      ],
    });
    const files: Blob[] = [];
    const created = vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    const { router } = await renderApp(projectPath(`analytics?${PERIOD}`));
    const column = async (by: string, wait: string) => {
      if (by !== "day") await router.navigate({ to: projectPath("analytics/breakdown"), search: { from: "2026-10-01", to: "2026-10-14", by } } as never);
      await breakdown();
      await waitFor(() =>
        expect(within(screen.getByLabelText("Usage breakdown", { selector: "[role=grid], [role=table]" })).getByText(wait)).toBeInTheDocument(),
      );
      await userEvent.click(screen.getByRole("button", { name: "Download CSV" }));
      const lines = (await (files.at(-1) as Blob).text()).trimEnd().split("\r\n");
      return { header: lines[0], names: lines.slice(1).map((l) => l.split(",")[0]) };
    };
    expect(await column("day", "13 Oct")).toEqual({ header: "Day,Id,Requests,Failed,Tokens,Cache hit,Media,Error rate,Avg tokens", names: ["13 Oct"] });
    expect((await column("route", "Route not recorded")).names).toEqual(["Chat → Messages (Anthropic)", "Images", "Route not recorded"]);
    created.mockRestore();
    click.mockRestore();
  });

  it("breaks usage down by source, the gateway's own apart, and opens what a source reported", async () => {
    signedIn();
    projectData({ sources: [externalSource()] });
    usage({
      source: [usageRow({ key: "gateway", requests: 10 }), usageRow({ key: "src_claude", requests: 6 }), usageRow({ key: "src_gone", requests: 1 })],
    });
    const { user, router } = await renderApp(projectPath(`analytics?${PERIOD}`));
    await breakdown();
    await user.click(screen.getByRole("radio", { name: "By source" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ by: "source" }));
    const table = await breakdown();
    await waitFor(() =>
      expect(bodyRows(table).map((r) => r.textContent)).toEqual([
        expect.stringContaining("Gateway"),
        expect.stringContaining("Claude Code, Ada's laptop"),
        expect.stringContaining("A source"),
      ]),
    );
    expect(within(table).getByRole("columnheader", { name: "Source" })).toBeInTheDocument();
    const files: Blob[] = [];
    const created = vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    const click = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
    await user.click(screen.getByRole("button", { name: "Download CSV" }));
    const lines = (await (files[0] as Blob).text()).trimEnd().split("\r\n");
    expect(lines.slice(1)).toEqual([
      expect.stringMatching(/^Gateway,/),
      expect.stringMatching(/^"Claude Code, Ada's laptop",/),
      expect.stringMatching(/^A source,/),
    ]);
    created.mockRestore();
    click.mockRestore();
    await user.click(bodyRows(table)[0] as HTMLElement);
    expect(router.state.location.pathname).toBe(projectPath("analytics/breakdown"));
    await user.click(bodyRows(table)[1] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")));
    expect(router.state.location.search).toMatchObject({ source_id: "src_claude" });
  });

  it("offers no breakdown by source without the right to see sources, even from the address", async () => {
    signedIn({ projectRights: without("sources.view") });
    projectData();
    usage({ day: [usageRow({ key: "2026-10-12", requests: 5 })] });
    await renderApp(projectPath(`analytics/breakdown?${PERIOD}&by=source`));
    await breakdown();
    expect(screen.queryByRole("radio", { name: "By source" })).not.toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "By day" })).toBeChecked();
  });

  it("opens the requests a row counts in the period's days", async () => {
    signedIn();
    projectData({ keys: [apiKey()], members: [projectMember()], accounts: [serviceAccount()], models: [catalogueModel()] });
    usage({
      model: [usageRow({ key: "anthropic/claude-sonnet-4-5" }), usageRow({ key: "unpriced", requests: 1 })],
      key: [usageRow({ key: "key_web" }), usageRow({ key: "playground", requests: 4 }), usageRow({ key: "source:src_claude", requests: 3 })],
      member: [usageRow({ key: "service_account:sa_deploy" }), usageRow({ key: "user:usr_grace", requests: 2 })],
      route: [usageRow({ key: "openai_chat:anthropic_messages:anthropic" }), usageRow({ key: "", requests: 1 })],
    });
    const { user, router } = await renderApp(projectPath(`analytics/models?${PERIOD}`));
    const VIEWS: Record<string, string> = { model: "Models", key: "Keys", member: "Members" };
    // An address from before the tabs had these, which goes on working.
    const open = async (by: string | null, row: number) => {
      if (by) {
        await router.navigate({ to: projectPath("analytics/breakdown"), search: { from: "2026-10-01", to: "2026-10-14", by } } as never);
      }
      const table = await breakdown(VIEWS[by ?? "model"]);
      await waitFor(() => expect(bodyRows(table).length).toBeGreaterThan(row));
      await user.click(bodyRows(table)[row] as HTMLElement);
    };
    const opened = async (search: Record<string, string>) => {
      await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")));
      expect(router.state.location.search).toEqual({ from: "2026-10-01", to: "2026-10-14", utc: true, ...search });
    };
    await open(null, 0);
    await opened({ model: "claude-sonnet-4-5", provider: "anthropic" });
    await open("model", 1);
    expect(router.state.location.pathname).toBe(projectPath("analytics/models"));
    await open("key", 0);
    await opened({ key: "key_web" });
    await open("key", 1);
    await opened({ source: "playground" });
    await open("key", 2);
    await opened({ source_id: "src_claude" });
    await open("member", 0);
    await opened({ member: "sa:sa_deploy" });
    await open("member", 1);
    await opened({ member: "user:usr_grace" });
    await open("route", 0);
    await opened({ ingress: "openai_chat", egress: "anthropic_messages", provider: "anthropic" });
    await open("route", 1);
    expect(router.state.location.pathname).toBe(projectPath("analytics/breakdown"));
  });

  it("opens a week's requests within the period, and offers no rows to open without the request log's right", async () => {
    signedIn();
    projectData();
    usage({ week: [usageRow({ key: "2026-06-01", requests: 3 }), usageRow({ key: "2026-09-28", requests: 5 })] });
    const { user, router } = await renderApp(projectPath("analytics?from=2026-06-03&to=2026-09-30"));
    const table = await breakdown();
    await waitFor(() => expect(bodyRows(table)).toHaveLength(2));
    await user.click(bodyRows(table)[1] as HTMLElement);
    await waitFor(() => expect(router.state.location.search).toEqual({ from: "2026-06-03", to: "2026-06-07", utc: true }));
    await router.navigate({ to: projectPath("analytics"), search: { from: "2026-06-03", to: "2026-09-30" } } as never);
    const again = await breakdown();
    await waitFor(() => expect(bodyRows(again)).toHaveLength(2));
    await user.click(bodyRows(again)[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.search).toEqual({ from: "2026-09-28", to: "2026-09-30", utc: true }));
  });

  it("keeps the rows a plain table for someone who can't read the request log", async () => {
    signedIn({ projectRights: without("logs.metadata.view") });
    projectData();
    usage({ day: [usageRow()] });
    await renderApp(projectPath(`analytics/breakdown?${PERIOD}`));
    expect(await screen.findByRole("table", { name: "Usage breakdown" })).toBeInTheDocument();
  });

  it("draws the efficiency view once the project's limits are in, since the forecast draws a budget's meter", async () => {
    signedIn();
    projectData();
    usage();
    const held: ((v: unknown) => void)[] = [];
    on("GET", "orgs/:org/projects/:project/limits", () => new Promise((r) => held.push(r)));
    await renderApp(projectPath(`analytics/efficiency?${PERIOD}`));
    await waitFor(() => expect(held.length).toBeGreaterThan(0));
    expect(screen.queryByRole("heading", { name: /^Forecast for / })).not.toBeInTheDocument();
    held.splice(0).forEach((r) => r(page([])));
    expect(await screen.findByRole("heading", { name: /^Forecast for / })).toBeInTheDocument();
  });

  it("keeps every column's width while the rows load and when they arrive, Media included", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    const held: ((rows: unknown) => void)[] = [];
    const answer = (rows: unknown) => held.splice(0).forEach((r) => r(rows));
    on("GET", `${USAGE}/span`, { first_day: "2026-09-01", last_day: "2026-10-14" });
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) => ((query.get("group_by") ?? "day") === "day" ? new Promise((r) => held.push(r)) : { data: [] }));
    const drawn = renderApp(projectPath(`analytics/breakdown?${PERIOD}`));
    const table = await breakdown();
    const template = () => (within(table).getAllByRole("row")[0] as HTMLElement).style.gridTemplateColumns;
    const loading = await waitFor(() => {
      expect(template()).not.toBe("");
      return template();
    });
    answer({
      data: [
        usageRow({
          key: "2026-10-13",
          requests: 1_234_567,
          cost: "1234.5",
          unpriced: 3,
          media: { images: 4, characters: 0, audio_ms: 0, videos: 0, video_ms: 0 },
        }),
      ],
    });
    await drawn;
    await waitFor(() => expect(bodyRows(table)[0]).toHaveTextContent("1,234,567"));
    expect(template()).toBe(loading);
  });

  it("draws the table under a ranking once the ranking's length is known", async () => {
    signedIn();
    projectData();
    let come: (rows: unknown) => void = () => {};
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) =>
      query.get("group_by") === "route" && query.get("from") === "2026-10-01" ? new Promise((r) => (come = r)) : { data: [] },
    );
    await renderApp(projectPath(`analytics/breakdown?${PERIOD}&by=route`));
    await screen.findByRole("list", { name: "Requests by route" });
    expect(screen.queryByLabelText("Usage breakdown", { selector: "[role=grid], [role=table]" })).not.toBeInTheDocument();
    come({ data: [usageRow({ key: "openai_images::", requests: 2 })] });
    await waitFor(async () => expect(bodyRows(await breakdown())[0]).toHaveTextContent("Images"));
  });

  it("offers a retry across the whole row when the rows fail without the right to see cost", async () => {
    signedIn({ projectRights: without("costs.view") });
    projectData();
    usage({ model: apiError(500, "internal", "Usage is down.") });
    await renderApp(projectPath(`analytics/models?${PERIOD}`));

    const table = await breakdown("Models");
    expect(await within(table).findByText("Couldn't load these rows")).toBeInTheDocument();
    expect(within(table).getByText("Couldn't load these rows").closest("[role=gridcell]")).toHaveAttribute("aria-colspan", "10");
  });

  it("leaves cost out without the right to see it", async () => {
    signedIn({ projectRights: without("costs.view", "models.view") });
    projectData({ models: [catalogueModel()] });
    usage({ model: [usageRow({ key: "anthropic/claude-sonnet-4-5" })] });
    await renderApp(projectPath(`analytics/models?${PERIOD}`));

    const table = await breakdown("Models");
    await waitFor(() => expect(bodyRows(table)[0]).toHaveTextContent("claude-sonnet-4-5"));
    expect(bodyRows(table)[0]).not.toHaveTextContent("Claude Sonnet 4.5");
    expect(within(table).queryByRole("columnheader", { name: "Cost" })).not.toBeInTheDocument();
    expect(screen.queryByText("Cost by model")).not.toBeInTheDocument();
    expect(requests("GET", "orgs/:org/projects/:project/models")).toHaveLength(0);
  });

  it("reads usage from the first day when the whole span is chosen", async () => {
    // Early in a month, the month's forecast reads the week before it.
    vi.setSystemTime(new Date("2026-12-02T12:00:00Z"));
    onTestFinished(() => void vi.useRealTimers());
    signedIn();
    projectData();
    usage();
    await renderApp(projectPath("analytics?period=all"));

    await breakdown();
    await waitFor(() => expect(requests("GET", USAGE).map((r) => r.query.get("from"))).toContain("2026-09-01"));
    expect(requests("GET", USAGE).map((r) => r.query.get("from"))).toContain("2026-11-25");
    expect(requests("GET", USAGE).every((r) => ["2026-09-01", "2026-11-25"].includes(r.query.get("from") ?? ""))).toBe(true);
  });

  it("loads the daily usage again from a chart that couldn't load", async () => {
    signedIn();
    projectData();
    let failing = true;
    on("GET", `${USAGE}/span`, { first_day: "2026-09-01", last_day: "2026-10-14" });
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) =>
      query.get("group_by") === "day" && failing
        ? apiError(403, "permission_denied", "Usage is hidden for now.")
        : { data: [usageRow({ key: "2026-10-13", requests: 7 })] },
    );
    const { user } = await renderApp(projectPath(`analytics?${PERIOD}`));

    const requestsChart = (await screen.findByRole("heading", { name: "Per day, UTC" })).closest("section") as HTMLElement;
    expect(await within(requestsChart).findByText("Couldn't load this chart")).toBeInTheDocument();
    failing = false;
    await user.click(within(requestsChart).getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(within(requestsChart).queryByText("Couldn't load this chart")).not.toBeInTheDocument());
    await waitFor(async () => expect(bodyRows(await breakdown())[0]).toHaveTextContent("13 Oct"));
  });

  it("loads the daily rows again from the breakdown", async () => {
    signedIn();
    projectData();
    let failing = true;
    on("GET", `${USAGE}/span`, { first_day: "2026-09-01", last_day: "2026-10-14" });
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) =>
      query.get("group_by") === "day" && failing
        ? apiError(403, "permission_denied", "Usage is hidden for now.")
        : { data: [usageRow({ key: "2026-10-13", requests: 7 })] },
    );
    const { user } = await renderApp(projectPath(`analytics/breakdown?${PERIOD}&by=day`));

    expect(await within(await breakdown()).findByText("Couldn't load these rows")).toBeInTheDocument();
    failing = false;
    await user.click(within(await breakdown()).getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(bodyRows(screen.getByRole("grid", { name: "Usage breakdown" }))[0]).toHaveTextContent("13 Oct"));
  });

  it("charts the weeks of a period longer than a quarter, and names the year of each when it spans two", async () => {
    signedIn();
    projectData();
    on("GET", `${USAGE}/span`, { first_day: "2025-10-01", last_day: "2026-10-14" });
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) => ({
      data: query.get("group_by") === "week" ? [usageRow({ key: "2025-10-20", requests: 3 }), usageRow({ key: "2026-10-12", requests: 7 })] : [],
    }));
    await renderApp(projectPath("analytics?from=2025-10-21&to=2026-10-14&by=day"));
    await breakdown();
    await waitFor(() =>
      expect(bodyRows(screen.getByRole("grid", { name: "Usage breakdown" })).map((r) => within(r).getAllByRole("gridcell")[0]?.textContent)).toEqual([
        "Week of 12 Oct 2026",
        "Week of 20 Oct 2025",
      ]),
    );
  });

  it("shows every amount in the organization's currency, with the rates it used", async () => {
    signedIn({ memberships: [myMembership({ org_currency: "EUR" })] });
    projectData();
    usage({
      day: [usageRow({ key: "2026-10-13", cost: "2", converted_cost: "1.8" }), usageRow({ cost: "1.25", converted_cost: "1.15", currency: "EUR" })],
      model: [usageRow({ key: "openai/gpt-5.4-mini", cost: "3.25", converted_cost: "2.95", currency: "EUR" })],
    });
    await renderApp(projectPath(`analytics?${PERIOD}`));

    fireEvent.click(await screen.findByRole("tab", { name: /^Cost(?! and)/ }));
    await waitFor(() => expect(chosenFigure()).toHaveTextContent(/€2\.95/));
    expect(screen.getByText("In EUR at each day's ECB rate; the latest is of 13 Nov 2026.")).toBeInTheDocument();
    const table = await breakdown();
    await waitFor(() => expect(within(table).getByText("€1.15")).toBeInTheDocument());
    expect(document.body).not.toHaveTextContent("$");
    expect(requests("GET", USAGE).some((r) => r.query.has("currency"))).toBe(false);
  });

  it("says which days use the latest rate when the period starts before the oldest rates", async () => {
    signedIn({ memberships: [myMembership({ org_currency: "GBP" })] });
    on("GET", "me/exchange-rates", exchangeRates({ first_day: "2026-10-05" }));
    projectData();
    usage({ day: [usageRow({ converted_cost: "0.94", currency: "GBP" })] });
    await renderApp(projectPath(`analytics?${PERIOD}`));

    expect(await screen.findByText("In GBP at each day's ECB rate; before 5 Oct 2026 at the rate of 13 Nov 2026.")).toBeInTheDocument();
  });

  it("names the rates' days as the gateway has them, west of UTC too", async () => {
    signedIn({ session: whoAmI({ timezone: "America/Los_Angeles" }), memberships: [myMembership({ org_currency: "GBP" })] });
    on("GET", "me/exchange-rates", exchangeRates({ first_day: "2026-10-05" }));
    projectData();
    usage({ day: [usageRow({ converted_cost: "0.94", currency: "GBP" })] });
    await renderApp(projectPath(`analytics?${PERIOD}`));

    expect(await screen.findByText("In GBP at each day's ECB rate; before 5 Oct 2026 at the rate of 13 Nov 2026.")).toBeInTheDocument();
    fireEvent.click(await screen.findByRole("tab", { name: /^Cost(?! and)/ }));
    await waitFor(() => expect(chosenFigure()).toHaveTextContent(/£0\.94/));
  });

  it("shows plain dollars without a note about rates in an organization that counts in US dollars", async () => {
    signedIn();
    projectData();
    usage({ day: [usageRow({ cost: "1.25" })] });
    await renderApp(projectPath(`analytics?${PERIOD}`));

    fireEvent.click(await screen.findByRole("tab", { name: /^Cost(?! and)/ }));
    await waitFor(() => expect(chosenFigure()).toHaveTextContent(/\$1\.25/));
    expect(screen.queryByText(/ECB rate/)).not.toBeInTheDocument();
    expect(screen.queryByRole("combobox", { name: "Currency" })).not.toBeInTheDocument();
  });

  it("chooses a period from the picker", async () => {
    signedIn();
    projectData();
    usage();
    const { user, router } = await renderApp(projectPath(`analytics?${PERIOD}`));

    await breakdown();
    await user.click(screen.getByRole("button", { description: "Period" }));
    const dialog = await screen.findByRole("dialog", { name: "Choose a date range" });
    await user.click(within(dialog).getByRole("option", { name: "Last 7 days" }));
    await waitFor(() => expect(router.state.location.search).toMatchObject({ period: "7d" }));
  });
});

describe("the analytics views", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("breaks the period down by model with shares, movers and a table that opens the request logs", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", `${USAGE}/span`, { first_day: "2026-09-01", last_day: "2026-10-14" });
    on("GET", `${USAGE}/timeline`, { data: [] });
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) => {
      if (query.get("group_by") !== "model") return { data: [] };
      return query.get("from") === "2026-10-01"
        ? {
            data: [
              usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 300, errors: 30, cost: "3" }),
              usageRow({ key: "openai/gpt-5.4-mini", requests: 100, cost: "1" }),
            ],
          }
        : { data: [usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 200 }), usageRow({ key: "openai/gpt-5.4-mini", requests: 200 })] };
    });
    const { user, router } = await renderApp(projectPath(`analytics/models?${PERIOD}`));

    expect(await screen.findByRole("tab", { name: "Models", selected: true })).toBeInTheDocument();
    const table = await screen.findByRole("grid", { name: "Models in the period" });
    await waitFor(() => expect(bodyRows(table)).toHaveLength(2));
    expect(bodyRows(table)[0]).toHaveTextContent(/Claude Sonnet 4\.5.*300.*↑50%.*75%.*10%/);
    expect(screen.getByRole("list", { name: /^Changed the most/ })).toHaveTextContent(/Claude Sonnet 4\.5.*↑50%.*\+100/);
    expect(screen.getByRole("list", { name: /^Changed the most/ })).toHaveTextContent(/gpt-5\.4-mini.*↓50%.*−100/);

    await user.click(bodyRows(table)[1] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")));
    // The model with its provider, in the period's days.
    expect(router.state.location.searchStr).toBe("?model=gpt-5.4-mini&provider=openai&from=2026-10-01&to=2026-10-14&utc=true");
  });

  it("names a model that had requests before and has none now among those that changed the most", async () => {
    vi.setSystemTime(new Date("2026-10-15T12:00:00Z"));
    onTestFinished(() => void vi.useRealTimers());
    signedIn();
    projectData({ models: [catalogueModel()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", `${USAGE}/span`, { first_day: "2026-09-01", last_day: "2026-10-14" });
    on("GET", `${USAGE}/timeline`, { data: [] });
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) => {
      if (query.get("group_by") !== "model") return { data: [] };
      return query.get("from") === "2026-10-01"
        ? { data: [usageRow({ key: "openai/gpt-5.4-mini", requests: 12 }), usageRow({ key: "openai/tools-only", requests: 0, tool_calls: 3 })] }
        : {
            data: [
              usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 5000 }),
              usageRow({ key: "openai/gpt-5.4-mini", requests: 10 }),
              usageRow({ key: "openai/tools-only", requests: 50 }),
              usageRow({ key: "openai/idle", requests: 0 }),
            ],
          };
    });
    const { user, router } = await renderApp(projectPath(`analytics/models?${PERIOD}`));

    const table = await screen.findByRole("grid", { name: "Models in the period" });
    await waitFor(() => expect(bodyRows(table)).toHaveLength(2));
    const movers = async () => {
      const list = await screen.findByRole("list", { name: /^Changed the most/ });
      await waitFor(() => expect(within(list).getAllByRole("link")).toHaveLength(3));
      return within(screen.getByRole("list", { name: /^Changed the most/ })).getAllByRole("link");
    };
    const rows = await movers();
    expect(rows[0]).toHaveTextContent(/Claude Sonnet 4\.5.*↓100%.*−5,000/);
    // Too few before for a percentage; how many they were still says it.
    expect(rows[1]).toHaveTextContent(/tools-only−50$/);
    expect(rows[2]).toHaveTextContent(/gpt-5\.4-mini\+2$/);

    // It called tools in this period, but its requests are all in the days before.
    await user.click(rows[1] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")));
    expect(router.state.location.searchStr).toBe("?model=tools-only&provider=openai&from=2026-09-17&to=2026-09-30&utc=true");
    router.history.back();
    await user.click((await movers())[0] as HTMLElement);
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("logs")));
    // Its requests are in the days before the period.
    expect(router.state.location.searchStr).toBe("?model=claude-sonnet-4-5&provider=anthropic&from=2026-09-17&to=2026-09-30&utc=true");
  });

  it("doesn't open the requests of what stopped once the request log is past those days", async () => {
    vi.setSystemTime(new Date("2027-01-05T12:00:00Z"));
    onTestFinished(() => void vi.useRealTimers());
    signedIn();
    projectData({ models: [catalogueModel()] });
    on("GET", `${USAGE}/span`, { first_day: "2026-09-01", last_day: "2026-10-14" });
    on("GET", `${USAGE}/timeline`, { data: [] });
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) => ({
      data: query.get("group_by") !== "model" ? [] : [usageRow({ key: query.get("from") === "2026-10-01" ? "openai/new" : "openai/old", requests: 5 })],
    }));
    await renderApp(projectPath(`analytics/models?${PERIOD}`));
    const list = await screen.findByRole("list", { name: /^Changed the most/ });
    await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(2));
    expect(within(list).getAllByRole("link")).toHaveLength(1);
    expect(within(list).getByRole("link")).toHaveTextContent("new");
  });

  it("orders a phone's table by the count it shows once another one is chosen", async () => {
    onPhone();
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({
      route: [
        usageRow({ key: "openai_images::", requests: 90, input_tokens: 10, output_tokens: 0 }),
        usageRow({ key: "openai_speech::", requests: 1, input_tokens: 9000, output_tokens: 0 }),
        usageRow({ key: "openai_videos::", requests: 50, input_tokens: 500, output_tokens: 0 }),
      ],
    });
    const { user } = await renderApp(projectPath(`analytics/breakdown?${PERIOD}&by=route`));
    const names = async () => bodyRows(await breakdown()).map((r) => /Images|Speech|Videos/.exec(r.textContent ?? "")?.[0]);
    await waitFor(async () => expect(await names()).toEqual(["Images", "Videos", "Speech"]));
    await user.click(within(within(await breakdown()).getByRole("columnheader", { name: /Requests/ })).getByRole("button"));
    await user.click(screen.getByRole("tab", { name: /^Tokens/ }));
    await waitFor(async () => expect(await names()).toEqual(["Speech", "Videos", "Images"]));
  });

  it("sizes the Models view's columns for German headers and values", async () => {
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({ model: [usageRow({ key: "anthropic/claude-sonnet-4-5", input_tokens: 129_400, output_tokens: 500 })] });
    await renderApp(projectPath(`analytics/models?${PERIOD}`), { locale: "de" });

    const table = await screen.findByRole("grid", { name: "Modelle im Zeitraum" });
    await waitFor(() => expect(bodyRows(table)[0]).toHaveTextContent("129,9 Tsd."));
    const header = within(table).getAllByRole("row")[0] as HTMLElement;
    expect(header.style.gridTemplateColumns).toBe("minmax(240px, 1fr) 104px 104px 88px 96px 120px 104px 112px 128px 120px 112px 200px");
  });

  it("lets Media give way first when the Models view is short of room, so it never hides a metric", async () => {
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue({
      width: 1300,
      height: 0,
      top: 0,
      left: 0,
      right: 1300,
      bottom: 0,
      x: 0,
      y: 0,
      toJSON: () => ({}),
    });
    signedIn();
    projectData({ models: [catalogueModel()] });
    usage({ model: [usageRow({ key: "anthropic/claude-sonnet-4-5", input_tokens: 129_400, output_tokens: 500 })] });
    await renderApp(projectPath(`analytics/models?${PERIOD}`), { locale: "de" });

    const table = await screen.findByRole("grid", { name: "Modelle im Zeitraum" });
    await waitFor(() => expect(bodyRows(table)[0]).toHaveTextContent("129,9 Tsd."));
    const header = within(table).getAllByRole("row")[0] as HTMLElement;
    expect(header.style.gridTemplateColumns).toBe("minmax(240px, 1fr) 104px 104px 88px 96px 120px 104px 112px 128px 120px");
  });

  it.each([
    [1084, ["Models", "Requests", "Change", "Share", "Failed", "Error rate", "Tokens", "Cache hit", "Cost"]],
    [916, ["Models", "Requests", "Change", "Share", "Error rate", "Tokens", "Cost"]],
    [640, ["Models", "Requests", "Change", "Cost"]],
  ])("gives way column by column in a table %ipx wide, instead of squeezing them, and the CSV keeps them all", async (width, headers) => {
    onPhone(width);
    vi.unstubAllGlobals();
    signedIn();
    projectData({ models: [catalogueModel()] });
    on("GET", "orgs/:org/projects/:project/logs", listed([]));
    on("GET", `${USAGE}/span`, { first_day: "2026-09-01", last_day: "2026-10-14" });
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) => ({
      data:
        query.get("group_by") !== "model"
          ? []
          : query.get("from") === "2026-10-01"
            ? [
                usageRow({
                  key: "anthropic/claude-sonnet-4-5",
                  requests: 300,
                  errors: 30,
                  input_tokens: 600,
                  output_tokens: 300,
                  cost: "3",
                  converted_cost: "3",
                }),
                usageRow({ key: "openai/gpt-5.4-mini", requests: 100, input_tokens: 100, output_tokens: 0, cost: null, converted_cost: null }),
              ]
            : [usageRow({ key: "anthropic/claude-sonnet-4-5", requests: 200 })],
    }));
    const files: Blob[] = [];
    vi.spyOn(URL, "createObjectURL").mockImplementation((b) => (files.push(b as Blob), "blob:csv"));
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (this: HTMLAnchorElement) {
      expect(this.download).toBe("usage-model-2026-10-01-2026-10-14.csv");
    });
    const { user } = await renderApp(projectPath(`analytics/models?${PERIOD}`));
    const table = await screen.findByRole("grid", { name: "Models in the period" });
    await waitFor(() => expect(bodyRows(table)).toHaveLength(2));
    expect(headersOf(table).map((h) => h.textContent)).toEqual(headers);
    expect(screen.getByText("2 rows")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Download CSV" }));
    await waitFor(() => expect(files).toHaveLength(1));
    expect((await (files[0] as Blob).text()).trimEnd().split("\r\n")).toEqual([
      "Models,Id,Requests,Failed,Tokens,Cache hit,Cost (USD),Change,Share,Error rate,Avg tokens,Avg cost",
      "Claude Sonnet 4.5,anthropic/claude-sonnet-4-5,300,30,900,0,3,0.5,0.75,0.1,3,0.01",
      "gpt-5.4-mini,openai/gpt-5.4-mini,100,0,100,0,,New,0.25,0,1,",
    ]);
  });

  it("sorts by the change, what is new last whichever way", async () => {
    signedIn();
    projectData();
    on("GET", `${USAGE}/span`, { first_day: "2026-09-01", last_day: "2026-10-14" });
    on("GET", USAGE, ({ query }: { query: URLSearchParams }) => {
      if (query.get("group_by") !== "model") return { data: [] };
      const rows = query.get("from") === "2026-10-01" ? { new: 900, up: 300, down: 100 } : { up: 200, down: 200 };
      return { data: Object.entries(rows).map(([id, requests]) => usageRow({ key: `openai/${id}`, requests })) };
    });
    const { user } = await renderApp(projectPath(`analytics/models?${PERIOD}`));
    const table = await screen.findByRole("grid", { name: "Models in the period" });
    await waitFor(() => expect(bodyRows(table)).toHaveLength(3));
    const order = () => bodyRows(table).map((r) => /new|up|down/.exec(r.textContent ?? "")?.[0]);
    expect(order()).toEqual(["new", "up", "down"]);
    const seen = [];
    for (let i = 0; i < 2; i++) {
      await user.click(within(table).getByRole("button", { name: "Change" }));
      seen.push(order().join(" "));
    }
    expect(seen.sort()).toEqual(["down up new", "up down new"]);
    // A share orders as its requests do.
    await user.click(within(table).getByRole("button", { name: "Share" }));
    expect(["new up down", "down up new"]).toContain(order().join(" "));
  });

  it("on a phone, puts an id that says more than the name under it", async () => {
    onPhone();
    signedIn();
    projectData({ models: [catalogueModel({ model_id: "claude-sonnet-4-5-20250929" })] });
    usage({ model: [usageRow({ key: "anthropic/claude-sonnet-4-5-20250929", requests: 12 })] });
    await renderApp(projectPath(`analytics/models?${PERIOD}`));
    const table = await screen.findByRole("grid", { name: "Models in the period" });
    await waitFor(() => expect(bodyRows(table)).toHaveLength(1));
    expect(within(table).getByText("claude-sonnet-4-5-20250929").parentElement).toBe(within(table).getByText("Claude Sonnet 4.5").parentElement);
  });

  it("keeps the period and the breakdown's grouping when it moves between views", async () => {
    signedIn();
    projectData();
    usage({});
    on("GET", `${USAGE}/timeline`, { data: [] });
    const { user, router } = await renderApp(projectPath(`analytics/breakdown?${PERIOD}&by=route`));
    await user.click(await screen.findByRole("tab", { name: "Members" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("analytics/members")));
    expect(router.state.location.search).toEqual({ from: "2026-10-01", to: "2026-10-14", by: "route" });
  });

  it.each([
    ["model", "models"],
    ["key", "keys"],
    ["member", "members"],
  ])("leads an old address of the breakdown by %s to its tab, with its period and figure, and Back past it", async (by, view) => {
    signedIn();
    projectData();
    usage({});
    on("GET", `${USAGE}/timeline`, { data: [] });
    const { router } = await renderApp(projectPath(`analytics/reliability?${PERIOD}`));
    await router.navigate({ href: projectPath(`analytics/breakdown?${PERIOD}&by=${by}&metric=tokens`) });
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath(`analytics/${view}`)));
    expect(router.state.location.search).toEqual({ from: "2026-10-01", to: "2026-10-14", metric: "tokens" });
    expect(await screen.findByRole("heading", { name: "Share of tokens" })).toBeInTheDocument();
    router.history.back();
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("analytics/reliability")));
  });

  it("opens the breakdown from a tab whose address still names an old grouping", async () => {
    signedIn();
    projectData();
    usage({});
    const { user, router } = await renderApp(projectPath(`analytics/members?${PERIOD}&by=key`));
    await user.click(await screen.findByRole("tab", { name: "Breakdown" }));
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("analytics/breakdown")));
    expect(await screen.findByRole("radio", { name: "By day" })).toBeChecked();
    expect(screen.getAllByRole("radio").map((r) => r.textContent)).not.toEqual(expect.arrayContaining(["By key"]));
  });
});
