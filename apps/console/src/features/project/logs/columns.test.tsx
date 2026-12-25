import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { setFormatLocale, setFormatTimeZone } from "@logicplanes/kaeso-ui/format";
import { loadUiMessages } from "@logicplanes/kaeso-ui/i18n";
import { DataTable, PROVIDER_MARKS, ProviderMarksProvider } from "@logicplanes/kaeso-ui";
import { logRow } from "~/test/fixtures/project-logs";
import { externalSource } from "~/test/fixtures/project";
import { applyLanguage } from "~/test/language";
import { COLUMNS, drawnColumns, isEmbedding, isRerank, logColumns, logsLayout, providerInModel, type ColumnId, type LogsLayout } from "./columns";
import type { LiveRow } from "./running";

const OPTIONAL = ["source", "request", "agent", "client", "alias", "formats", "cache", "fallbacks", "upstream"];
const shown = COLUMNS.filter((c) => !OPTIONAL.includes(c));

function drawingOf(id: string): string {
  const d = PROVIDER_MARKS[id]?.d;
  if (!d) throw new Error(`no drawing for ${id}`);
  return d;
}

describe("logsLayout", () => {
  it("keeps the provider's name while the columns people compare fit, and its mark alone below that", () => {
    expect(logsLayout(0, false, true, shown)).toBe("wide");
    expect(logsLayout(1200, false, true, shown)).toBe("wide");
    expect(logsLayout(1000, false, true, shown)).toBe("medium");
    expect(logsLayout(1000, false, false, ["time", "status", "model", "provider"])).toBe("wide");
    expect(logsLayout(1000, false, true, ["duration"])).toBe("wide");
    expect(logsLayout(700, false, true, shown)).toBe("narrow");
    expect(logsLayout(1200, true, true, shown)).toBe("phone");
  });

  it("keeps every column at full width in a 1440 pixel window, in every language", async () => {
    const grid1440 = 1136;
    for (const language of ["en", "de", "zh-CN"] as const) {
      await applyLanguage(language);
      expect(logsLayout(grid1440, false, true, shown), language).toBe("wide");
    }
    await applyLanguage("en");
  });
});

describe("beside the sidebar", () => {
  afterEach(async () => {
    vi.restoreAllMocks();
    await applyLanguage("en");
  });

  /** The columns a list of days draws in a window, whose sidebar, rail and gutters take 356 pixels of it. */
  async function drawn(language: "en" | "de" | "zh-CN", window: number): Promise<string[]> {
    await applyLanguage(language);
    const grid = window - 356;
    vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockReturnValue(DOMRect.fromRect({ width: grid }));
    const layout = logsLayout(grid + 48, false, true, shown);
    const all = logColumns({ sourceOf: () => undefined, spansDays: true, layout, keyName: (id) => id, partyName: (p) => p.id ?? "", providerName: (id) => id });
    const { container } = render(
      <DataTable aria-label="Requests" data={[logRow()]} columns={drawnColumns(shown, layout).map((c) => all[c])} getRowId={(r) => r.id} />,
    );
    const columns = drawnColumns(shown, layout);
    const heads = [...container.querySelectorAll("[role=columnheader]")].map((h) => h.textContent);
    const ids = columns.filter((c) => heads.includes((all[c].header as () => string)()));
    cleanup();
    return ids;
  }

  const main = ["time", "status", "model", "duration", "tokens", "cost"];
  const named = ["time", "status", "model", "provider", "duration", "tokens", "cost"];
  it.each([
    [1280, main],
    // A model's id and what went wrong beside it need the room more than the provider's name, which its mark says too.
    [1366, main],
    [1440, named],
    // With the endpoint a failed request's model would be cut to a few letters.
    [1536, named],
    [1728, ["time", "status", "endpoint", "model", "provider", "duration", "tokens", "cost", "key"]],
  ])("shows the same columns in every language in a window %i pixels wide", async (window, columns) => {
    for (const language of ["en", "de", "zh-CN"] as const) expect((await drawn(language, window)).toSorted(), language).toEqual(columns.toSorted());
  });
});

function LogTable({ layout, spansDays = true, row = logRow() }: { layout: LogsLayout; spansDays?: boolean; row?: LiveRow }) {
  const all = logColumns({
    sourceOf: () => undefined,
    spansDays,
    layout,
    keyName: (id) => id,
    partyName: (p) => p.id ?? "",
    providerName: (id) => ({ openai: "OpenAI" })[id] ?? id,
  });
  return <DataTable aria-label="Requests" data={[row]} columns={COLUMNS.map((c) => all[c])} getRowId={(r) => r.id} />;
}

function table(layout: LogsLayout, spansDays = true, row: LiveRow = logRow()) {
  render(<LogTable layout={layout} spansDays={spansDays} row={row} />);
  return screen.getAllByRole("cell");
}

describe("logColumns", () => {
  beforeEach(() => setFormatTimeZone("UTC"));

  it("names the time zone of the start time and shows the provider by name", () => {
    const cells = table("wide");
    expect(screen.getAllByRole("columnheader")[0]).toHaveTextContent("Started (UTC)");
    expect(cells[0]?.textContent).toMatch(/\d{2}:\d{2}:\d{2}$/);
    expect(screen.getByRole("columnheader", { name: /^Provider/ })).toBeInTheDocument();
    expect(screen.getByText("OpenAI")).toBeInTheDocument();
  });

  it("shows the provider icon for a server that runs Docker Model Runner, never Docker's symbol, at every width", () => {
    const symbol = drawingOf("docker-model-runner");
    for (const layout of ["wide", "medium", "narrow", "phone"] as const) {
      const { container } = render(
        <ProviderMarksProvider markOf={(id) => (id === "build-02" ? "docker-model-runner" : undefined)}>
          <LogTable layout={layout} row={logRow({ provider: "build-02", model: "ai/gemma4" })} />
        </ProviderMarksProvider>,
      );
      expect(container.querySelector(`path[d="${symbol}"]`), layout).toBeNull();
      cleanup();
    }
  });

  it("puts the provider's mark before the model id, named by a tooltip, when the table is narrower", () => {
    const all = logColumns({
      sourceOf: () => undefined,
      spansDays: true,
      layout: "medium",
      withProvider: true,
      keyName: (id) => id,
      partyName: (p) => p.id ?? "",
      providerName: (id) => ({ openai: "OpenAI" })[id] ?? id,
    });
    render(<DataTable aria-label="Requests" data={[logRow()]} columns={[all.time, all.status, all.model, all.duration]} getRowId={(r) => r.id} />);
    expect(screen.queryByRole("columnheader", { name: /^Provider/ })).toBeNull();
    expect(screen.queryByText("OpenAI")).toBeNull();
    const model = screen.getAllByRole("cell")[2] as HTMLElement;
    expect(within(model).getByRole("img", { name: "OpenAI" })).toBeInTheDocument();
    expect([...model.querySelectorAll(".\\@container > *")].map((e) => e.textContent)).toEqual(["", "gpt-5.4-mini"]);
  });

  it("folds the provider into the model only where its column would hold the mark alone", () => {
    expect(providerInModel("wide", shown)).toBe(false);
    expect(providerInModel("medium", shown)).toBe(true);
    expect(providerInModel("narrow", shown)).toBe(true);
    expect(providerInModel("phone", shown)).toBe(false);
    expect(
      providerInModel(
        "medium",
        shown.filter((c) => c !== "provider"),
      ),
    ).toBe(false);
    const withoutModel = shown.filter((c) => c !== "model");
    expect(providerInModel("medium", withoutModel)).toBe(false);
    expect(providerInModel("narrow", withoutModel)).toBe(false);
  });

  it("stacks a day's time into a narrow column on a phone, leaving the model the room", () => {
    const [started] = table("phone");
    expect(screen.getAllByRole("row")[1]?.style.gridTemplateColumns).toMatch(/^88px 80px /);
    expect(started?.querySelectorAll("time > *")).toHaveLength(2);
  });

  it("gives the phone's Started column room for its whole header in Chinese", async () => {
    await applyLanguage("zh-CN");
    try {
      table("phone");
      expect(screen.getAllByRole("row")[1]?.style.gridTemplateColumns).toMatch(/^96px 80px /);
    } finally {
      await applyLanguage("en");
    }
  });

  it("writes a phone's tokens the shorter way, so a German thousand doesn't push the output out of its cell", async () => {
    setFormatLocale("de", await loadUiMessages("de"));
    try {
      const usage = { ...logRow().usage, input_tokens: 2124, cache_read_tokens: 0, cache_write_tokens: 0, output_tokens: 96 };
      const figures = (row: ReturnType<typeof logRow>) => table("phone", true, row)[COLUMNS.indexOf("cost")];
      expect(figures(logRow({ usage }))).toHaveTextContent(/2\.124 \/ 96$/);
      cleanup();
      expect(figures(logRow({ usage: { ...usage, input_tokens: 1_234_567 } }))).toHaveTextContent(/1,23 Mio\. \/ 96$/);
    } finally {
      setFormatLocale("en");
    }
  });

  it.each([
    ["en", "13:58", "14 Oct"],
    ["de", "13:58", "14. Okt."],
    ["zh-CN", "13:58", "10月14日"],
  ] as const)("says on a phone why a request failed, then today's clock or another day's date, never a cut one, in %s", async (language, clock, day) => {
    vi.setSystemTime(new Date("2026-10-15T23:30:00Z"));
    await applyLanguage(language);
    try {
      const failed = (started_at: string, spansDays = true) => {
        const cell = table("phone", spansDays, logRow({ status: 400, error_kind: "unsupported", started_at }))[COLUMNS.indexOf("model")];
        // Whole or wrapped out of sight: the line never shrinks the time.
        expect(cell?.querySelector("time")?.parentElement).toHaveClass("shrink-0");
        expect(cell?.querySelector("time")?.closest(".whole-pieces")).not.toBeNull();
        const text = [cell?.querySelector("time")?.textContent, cell?.textContent?.endsWith(cell.querySelector("time")?.textContent ?? "-")];
        cleanup();
        return text;
      };
      expect(failed("2026-10-15T13:58:07Z")).toEqual([clock, true]);
      expect(failed("2026-10-14T13:58:07Z")).toEqual([day, true]);
      expect(failed("2025-10-15T13:58:07Z")).not.toContain(clock);
      expect(failed("2026-10-14T13:58:07Z", false)).toEqual([clock, true]);
    } finally {
      await applyLanguage("en");
      vi.useRealTimers();
    }
  });

  it("drops the seconds from a day's time on a tablet", () => {
    const [started] = table("narrow");
    expect(started?.textContent).toMatch(/\d{2}:\d{2}$/);
    expect(started?.textContent).not.toMatch(/:\d{2}:\d{2}/);
  });

  // Safari's English puts "at" between the two, which pushed the minutes out of the column.
  it.each([
    ["en", "14 Oct, 13:58"],
    ["de", "14. Okt., 13:58"],
    ["zh-CN", "10月14日 13:58"],
  ] as const)("writes a day and its time as short in every browser, in %s", async (language, text) => {
    await applyLanguage(language);
    try {
      expect(table("narrow", true, logRow({ started_at: "2026-10-14T13:58:07Z" }))[0]).toHaveTextContent(text);
    } finally {
      await applyLanguage("en");
    }
  });

  it("keeps the seconds within one hour on a phone", () => {
    expect(table("phone", false)[0]?.textContent).toMatch(/^\d{2}:\d{2}:\d{2}$/);
    expect(screen.getAllByRole("columnheader")[0]).toHaveTextContent(/^Started$/);
  });

  it("puts the model first in its cell, then the outcome, the source and the message", () => {
    const all = logColumns({
      sourceOf: () => undefined,
      spansDays: true,
      keyName: (id) => id,
      partyName: (p) => p.id ?? "",
      providerName: (id) => ({ openai: "OpenAI" })[id] ?? id,
    });
    render(
      <DataTable
        aria-label="Requests"
        data={[logRow({ status: 499, error_kind: "client_disconnected", error_message: "The app closed the connection.", source: "playground" })]}
        columns={[all.model]}
        getRowId={(r) => r.id}
      />,
    );
    const parts = [...screen.getByRole("cell").querySelectorAll(".\\@container > *")].map((e) => e.textContent);
    expect(parts).toEqual(["gpt-5.4-mini", "Client disconnected", "Playground", "The app closed the connection."]);
  });

  it("shows the client, alias, formats, response cache, fallbacks and the provider's request id", () => {
    const all = logColumns({ sourceOf: () => undefined, spansDays: true, keyName: (id) => id, partyName: (p) => p.id ?? "", providerName: (id) => id });
    const ids = ["client", "alias", "formats", "cache", "fallbacks", "upstream"] as const;
    const rows = [
      logRow({
        id: "req_1",
        client_ip: "203.0.113.9",
        alias: "fast",
        ingress_dialect: "openai_chat",
        egress_dialect: "anthropic_messages",
        response_cache: "hit",
        fallbacks: [
          {
            catalogue_model_id: "cm_1",
            model: "anthropic/claude-haiku-4-5",
            path: "route",
            status: 529,
            error_kind: "overloaded",
            error_message: "",
            duration_ms: 10,
            skipped: false,
            retried: false,
          },
          // Tried again, so not a fallback.
          {
            catalogue_model_id: "cm_1",
            model: "anthropic/claude-haiku-4-5",
            path: "route",
            status: 529,
            error_kind: "overloaded",
            error_message: "",
            duration_ms: 10,
            skipped: false,
            retried: true,
          },
        ],
        upstream_request_id: "req_upstream_1",
      }),
      logRow({
        id: "req_2",
        alias: null,
        ingress_dialect: "openai_chat",
        egress_dialect: "openai_chat",
        response_cache: null,
        fallbacks: [],
        upstream_request_id: "",
      }),
      logRow({ id: "req_3", response_cache: "miss" }),
      logRow({ id: "req_4", response_cache: "bypass" }),
    ];
    render(<DataTable aria-label="Requests" data={rows} columns={ids.map((c) => all[c])} getRowId={(r) => r.id} />);
    const [first, second] = screen.getAllByRole("row").slice(1);
    const texts = (row: HTMLElement | undefined) =>
      within(row as HTMLElement)
        .getAllByRole("cell")
        .map((c) => c.textContent);
    expect(texts(first)).toEqual(["203.0.113.9", "fast", "OpenAI Chat Completions → Anthropic Messages", "Hit", "1", "req_upstream_1"]);
    expect(texts(second)).toEqual(["203.0.113.7", "", "OpenAI Chat Completions", "", "", ""]);
    expect(
      screen
        .getAllByRole("row")
        .slice(3)
        .map((r) => texts(r)[3]),
    ).toEqual(["Miss", "Bypass"]);
  });

  it("names the model the app asked for, then the outcome, when a request was refused before a model was chosen", () => {
    const all = logColumns({
      sourceOf: () => undefined,
      spansDays: true,
      keyName: (id) => id,
      partyName: (p) => p.id ?? "",
      providerName: (id) => ({ openai: "OpenAI" })[id] ?? id,
    });
    render(
      <DataTable
        aria-label="Requests"
        data={[logRow({ status: 400, model: "", provider: "", error_kind: "invalid_request" })]}
        columns={[all.model]}
        getRowId={(r) => r.id}
      />,
    );
    const parts = [...screen.getByRole("cell").querySelectorAll(".\\@container > *")].map((e) => e.textContent);
    expect(parts).toEqual(["gpt-5.4-mini", "Invalid request"]);
  });

  it("names the provider under a visible header wherever its column is shown on a phone", () => {
    table("phone");
    expect(screen.getByRole("columnheader", { name: /^Provider/ })).toHaveTextContent("Provider");
    expect(screen.getByText("OpenAI")).toBeInTheDocument();
  });

  it("leaves the provider cell empty when a request was refused before a provider was chosen", () => {
    const all = logColumns({
      sourceOf: () => undefined,
      spansDays: true,
      layout: "narrow",
      keyName: (id) => id,
      partyName: (p) => p.id ?? "",
      providerName: (id) => id,
    });
    render(
      <DataTable
        aria-label="Requests"
        data={[logRow({ status: 400, model: "", provider: "", error_kind: "invalid_request" })]}
        columns={[all.provider]}
        getRowId={(r) => r.id}
      />,
    );
    expect(screen.getByRole("cell").textContent).toBe("");
    expect(within(screen.getByRole("cell")).queryByRole("img")).not.toBeInTheDocument();
  });

  it("gives a successful Playground request's tag room sooner than a failed one's", () => {
    const all = logColumns({
      sourceOf: () => undefined,
      spansDays: true,
      keyName: (id) => id,
      partyName: (p) => p.id ?? "",
      providerName: (id) => ({ openai: "OpenAI" })[id] ?? id,
    });
    render(
      <DataTable
        aria-label="Requests"
        data={[logRow({ source: "playground" }), logRow({ id: "req_0002", source: "playground", status: 429, error_kind: "rate_limited" })]}
        columns={[all.model]}
        getRowId={(r) => r.id}
      />,
    );
    const [ok, failed] = screen.getAllByText("Playground").map((e) => e.closest("[class*=':inline-flex']"));
    expect(ok).toHaveClass("@cell-sm:inline-flex");
    expect(failed).toHaveClass("@min-[272px]:inline-flex");
  });

  it("shows what a media request made in place of tokens it didn't count", () => {
    const all = logColumns({ sourceOf: () => undefined, spansDays: true, keyName: (id) => id, partyName: (p) => p.id ?? "", providerName: (id) => id });
    const zero = { input_tokens: 0, output_tokens: 0, cache_read_tokens: 0, cache_write_tokens: 0, reasoning_tokens: 0, estimated: false };
    const media = (id: string, unit: string, input: number, output: number) => logRow({ id, usage: zero, media: { unit, input, output, detail: "" } });
    render(
      <DataTable
        aria-label="Requests"
        data={[
          media("req_1", "image", 0, 1),
          media("req_2", "character", 17, 0),
          media("req_3", "millisecond", 4200, 0),
          media("req_4", "video", 1, 6000),
          media("req_5", "image", 2, 0),
          logRow({ id: "req_6", media: { unit: "image", input: 1, output: 1, detail: "" } }),
        ]}
        columns={[all.tokens]}
        getRowId={(r) => r.id}
      />,
    );
    const cells = screen.getAllByRole("cell").map((c) => c.textContent);
    expect(cells.slice(0, 5)).toEqual(["1 image", "17 characters", "4.2 s audio", "1 video · 6 s", "2 images sent"]);
    expect(cells[5]).toMatch(/^\d[\d,]* \/ \d/);
  });

  it("shows how much of the input was read from the cache, and marks a request sent without a breakpoint", () => {
    const all = logColumns({ sourceOf: () => undefined, spansDays: true, keyName: (id) => id, partyName: (p) => p.id ?? "", providerName: (id) => id });
    const usage = { input_tokens: 25, output_tokens: 10, cache_read_tokens: 75, cache_write_tokens: 0, reasoning_tokens: 0, estimated: false };
    render(
      <DataTable
        aria-label="Requests"
        data={[
          logRow({ usage }),
          logRow({
            id: "req_0002",
            egress_dialect: "anthropic_messages",
            cache_breakpoints: 0,
            usage: { ...usage, input_tokens: 563_000, cache_read_tokens: 0 },
          }),
          logRow({ id: "req_0003", ingress_dialect: "openai_embeddings", egress_dialect: "openai_embeddings" }),
          logRow({ id: "req_0004", egress_dialect: "anthropic_messages", cache_breakpoints: 0, usage: { ...usage, input_tokens: 10, cache_read_tokens: 90 } }),
          logRow({
            id: "req_0005",
            egress_dialect: "anthropic_messages",
            cache_breakpoints: 0,
            usage: { ...usage, input_tokens: 40, cache_read_tokens: 0, cache_write_tokens: 60 },
          }),
        ]}
        columns={[all.tokens]}
        getRowId={(r) => r.id}
      />,
    );
    const [cached, unmarked, embedding, cachedWithoutMarks, writtenWithoutMarks] = screen.getAllByRole("cell");
    expect(cached).toHaveTextContent("100 / 10· 75%");
    expect(within(cached as HTMLElement).getByText("· 75%")).toHaveClass("text-fg-tertiary");
    expect(unmarked).toHaveTextContent("563,000 / 10· 0%");
    expect(within(unmarked as HTMLElement).getByText("· 0%")).toHaveClass("text-warning-text");
    expect(within(unmarked as HTMLElement).getByRole("img", { name: "No cache breakpoint" })).toBeInTheDocument();
    expect(within(cached as HTMLElement).queryByRole("img")).not.toBeInTheDocument();
    expect(embedding).toHaveTextContent(/^120 \/ 48$/);
    expect(cachedWithoutMarks).toHaveTextContent("100 / 10· 90%");
    expect(within(cachedWithoutMarks as HTMLElement).getByText("· 90%")).toHaveClass("text-fg-tertiary");
    expect(writtenWithoutMarks).toHaveTextContent("100 / 10· 0%");
    expect(within(writtenWithoutMarks as HTMLElement).getByText("· 0%")).toHaveClass("text-fg-tertiary");
  });
});

describe("isRerank", () => {
  it("knows rerank requests by either format, which no provider caches, apart from embeddings", () => {
    expect(isRerank({ ingress_dialect: "cohere_rerank", egress_dialect: "cohere_rerank" })).toBe(true);
    expect(isRerank({ ingress_dialect: "cohere_rerank", egress_dialect: "voyage_rerank" })).toBe(true);
    expect(isRerank({ ingress_dialect: "cohere_rerank", egress_dialect: "jina_rerank" })).toBe(true);
    expect(isRerank({ ingress_dialect: "openai_chat", egress_dialect: "openai_chat" })).toBe(false);
    expect(isEmbedding({ ingress_dialect: "cohere_rerank", egress_dialect: "cohere_rerank" })).toBe(false);
  });
});

describe("observed requests", () => {
  it("are tagged, and name the source that reported them where a key would be", () => {
    const sources = [externalSource()];
    const all = logColumns({
      spansDays: true,
      keyName: (id) => id,
      partyName: (p) => p.id ?? "",
      providerName: (id) => id,
      sourceOf: (id) => sources.find((x) => x.id === id),
    });
    const rows = [
      logRow({ id: "req_seen", source: "observed", source_id: "src_claude", key_id: null }),
      logRow({ id: "req_gone", source: "observed", source_id: "src_gone", key_id: null }),
      logRow({ id: "req_play", source: "playground", key_id: null }),
      logRow({ id: "req_failed", source: "observed", source_id: "src_claude", key_id: null, status: 429, error_kind: "rate_limited" }),
      logRow({ id: "req_api" }),
    ];
    render(<DataTable aria-label="Requests" data={rows} columns={[all.model, all.key, all.source]} getRowId={(r) => r.id} />);
    const [seen, gone, play, failed, api] = screen.getAllByRole("row").slice(1);
    expect(failed).toHaveTextContent("Observed");
    expect(seen).toHaveTextContent("Observed");
    expect(within(seen as HTMLElement).getAllByText("Claude Code, Ada's laptop")).toHaveLength(2);
    expect(within(gone as HTMLElement).getAllByText("A source")).toHaveLength(2);
    expect(play).toHaveTextContent("Playground");
    expect(api).toHaveTextContent("API");
    expect(api).not.toHaveTextContent("Observed");
  });

  it("shows a dash for a duration the source didn't send, not 0 ms", () => {
    const all = logColumns({ sourceOf: () => undefined, spansDays: true, keyName: (id) => id, partyName: (p) => p.id ?? "", providerName: (id) => id });
    render(
      <DataTable
        aria-label="Requests"
        data={[logRow({ id: "req_a", source: "observed", duration_ms: null }), logRow({ id: "req_b", duration_ms: 1250 })]}
        columns={[all.duration]}
        getRowId={(r) => r.id}
      />,
    );
    expect(screen.getAllByRole("cell").map((c) => c.textContent)).toEqual(["—", "1.3 s"]);
  });

  it("show a dash for the key without the project's sources", () => {
    const all = logColumns({ sourceOf: () => undefined, spansDays: true, keyName: (id) => id, partyName: (p) => p.id ?? "", providerName: (id) => id });
    render(<DataTable aria-label="Requests" data={[logRow({ key_id: null })]} columns={[all.key]} getRowId={(r) => r.id} />);
    expect(screen.getAllByRole("cell")[0]).toHaveTextContent("—");
  });
});

describe("a phone's row", () => {
  beforeEach(() => setFormatTimeZone("UTC"));

  function phoneTable(row: LiveRow, chosen: readonly ColumnId[]) {
    const all = logColumns({
      sourceOf: () => undefined,
      spansDays: true,
      layout: "phone",
      shown: chosen,
      output: new Map(),
      keyName: (id) => id,
      partyName: (p) => p.id ?? "",
      providerName: (id) => ({ openai: "OpenAI" })[id] ?? id,
    });
    return <DataTable aria-label="Requests" data={[row]} columns={drawnColumns(chosen, "phone").map((c) => all[c])} getRowId={(r) => r.id} />;
  }

  function phone(row: LiveRow, chosen: readonly ColumnId[] = shown) {
    const { unmount } = render(phoneTable(row, chosen));
    const read = { heads: screen.getAllByRole("columnheader").map((h) => h.textContent), cells: screen.getAllByRole("cell").map((c) => c.textContent) };
    unmount();
    return read;
  }

  it("gives up the duration on the narrowest phones only beside the start", () => {
    const hides = (chosen: readonly ColumnId[]) => {
      const { container, unmount } = render(phoneTable(logRow(), chosen));
      const hidden = [...container.querySelectorAll("*")].some((el) => el.classList.contains("max-[374px]:hidden"));
      unmount();
      return hidden;
    };
    expect(hides(["time", "duration"])).toBe(true);
    expect(hides(["duration"])).toBe(false);
  });

  it("draws only what is chosen, and the provider's name once the model is not", () => {
    expect(drawnColumns(["key"], "phone")).toEqual(["key"]);
    expect(phone(logRow(), ["provider"]).cells).toEqual(["OpenAI"]);
    expect(phone(logRow({ provider: "" }), ["provider", "status"]).cells).toEqual(["200OK"]);
    expect(phone(logRow(), ["tokens"])).toMatchObject({ heads: [expect.stringContaining("Tokens")], cells: ["120 / 48"] });
    expect(phone(logRow(), ["cost"]).cells[0]).toMatch(/^\$[\d.]+$/);
  });

  it("says how a request failed in place of how long it took", () => {
    const [request] = phone(logRow({ status: 429, error_kind: "rate_limited" })).cells;
    expect(request).toContain("Rate limited");
    expect(request).not.toContain("1.3 s");
  });

  it("marks a request that tripped an agent rule", () => {
    const plain = phone(logRow(), ["model"]).cells[0];
    expect(phone(logRow({ agent_tripped: [{ rule: "repeats", count: 8, action: "stop" }] }), ["model"]).cells[0]).not.toBe(plain);
  });

  it("names what was asked for when no model was chosen, and a dash for a duration the source didn't send", () => {
    expect(phone(logRow({ model: "", requested_model: "old-name" }), ["model"]).cells).toEqual(["old-name"]);
    expect(phone(logRow({ model: "", requested_model: "" }), ["model"]).cells).toEqual(["/v1/chat/completions"]);
    expect(phone(logRow({ duration_ms: null }), ["duration"]).cells).toEqual(["—"]);
  });

  it("shows what a media request made, and marks tokens that are an estimate", () => {
    const none = { ...logRow().usage, input_tokens: 0, cache_read_tokens: 0, cache_write_tokens: 0, output_tokens: 0 };
    expect(phone(logRow({ usage: none, media: { unit: "image", input: 0, output: 1, detail: "" } }), ["tokens"]).cells).toEqual(["1 image"]);
    // Its duration stands in the same row: two times, so the second says what it measures.
    expect(phone(logRow({ usage: none, media: { unit: "millisecond", input: 4200, output: 0, detail: "" } }), ["tokens"]).cells).toEqual(["4.2 s audio"]);
    expect(phone(logRow({ usage: { ...logRow().usage, estimated: true } }), ["tokens"]).cells).toEqual(["≈ 120 / 48"]);
  });
});
