import { describe, expect, it } from "vitest";
import type { PriceVersionView, ProjectPriceView } from "~/api/generated/types";
import { csvRows, parsePricesCsv, pricesCsv } from "./price-csv";

const NOW = new Date("2026-12-20T09:00:00Z");

function version(overrides: Partial<PriceVersionView> = {}): PriceVersionView {
  return {
    id: "price_01",
    provider: "openai",
    model_id: "gpt-4o",
    starts_at: "2026-12-01T00:00:00Z",
    prices: null,
    percent: null,
    removed: false,
    note: "",
    catalogue: null,
    created_by: { kind: "user", id: "usr_1" },
    created_at: "2026-12-01T00:00:00Z",
    ...overrides,
  };
}

function row(overrides: Partial<ProjectPriceView> = {}): ProjectPriceView {
  return { provider: "openai", model_id: "gpt-4o", current: version(), scheduled: [], catalogue_changed: false, ...overrides };
}

describe("price list files", () => {
  it("write each version in force or scheduled on a line of its own, and read back what they wrote", () => {
    const text = pricesCsv([
      row({
        current: version({ prices: { input_price: "2.10", output_price: "8", currency: "EUR" }, note: "Contract, 2027" }),
        scheduled: [version({ id: "price_02", starts_at: "2027-01-01T00:00:00Z", percent: "80" })],
      }),
      row({ model_id: null, current: version({ model_id: null, percent: "90", note: "=HYPERLINK(1)" }) }),
      row({ model_id: "gone", current: null, scheduled: [] }),
    ]);
    const lines = text.trim().split("\n");
    expect(lines[0]).toBe(
      "provider,model_id,starts_at,percent,currency,input_price,output_price,cache_read_price,cache_write_price,cache_write_1h_price,reasoning_price,input_image_price,output_image_price,cache_read_image_price,input_audio_price,output_audio_price,cache_read_audio_price,note",
    );
    expect(lines).toHaveLength(4);
    expect(lines[1]).toBe('openai,gpt-4o,2026-12-01T00:00:00Z,,EUR,2.10,8,,,,,,,,,,,"Contract, 2027"');
    expect(lines[3]).toBe("openai,,2026-12-01T00:00:00Z,90,,,,,,,,,,,,,,'=HYPERLINK(1)");

    const back = parsePricesCsv(text, NOW);
    expect(back.problem).toBeNull();
    expect(back.sets).toEqual([
      { provider: "openai", model_id: "gpt-4o", prices: { input_price: "2.10", output_price: "8", currency: "EUR" }, note: "Contract, 2027" },
      { provider: "openai", model_id: "gpt-4o", percent: "80", starts_at: "2027-01-01T00:00:00.000Z" },
      { provider: "openai", percent: "90", note: "=HYPERLINK(1)" },
    ]);
  });

  it("leave a percentage that is in force already as it is, also in a file without notes", () => {
    const known = [row({ current: version({ percent: "80" }) })];
    const file = (percent: string) => `provider,model_id,starts_at,percent\nopenai,gpt-4o,2026-12-01T00:00:00Z,${percent}`;
    expect(parsePricesCsv(file("80.0"), NOW, known)).toMatchObject({ sets: [], unchanged: 1, problem: null });
    expect(parsePricesCsv(file("75"), NOW, known)).toMatchObject({ sets: [{ provider: "openai", model_id: "gpt-4o", percent: "75" }], unchanged: 0 });
    const noted = [row({ current: version({ percent: "80", note: "Contract" }) })];
    expect(parsePricesCsv(file("80"), NOW, noted).unchanged, "it takes the note away").toBe(0);
  });

  it("read quoted cells with commas, quotes and line breaks, and Windows line ends", () => {
    expect(csvRows('a,"b,c","say ""hi""\nthere"\r\n1,2,3\r\n')).toEqual([
      ["a", "b,c", 'say "hi"\nthere'],
      ["1", "2", "3"],
    ]);
  });

  it("name the line and what is wrong with it", () => {
    const head = "provider,model_id,input_price,percent,starts_at";
    expect(parsePricesCsv("", NOW).problem).toEqual({ line: 1, message: "The file has no lines." });
    expect(parsePricesCsv("model_id\nx", NOW).problem?.line).toBe(1);
    expect(parsePricesCsv("provider,colour\nopenai,red", NOW).problem).toEqual({ line: 1, message: "The column `colour` isn't one Kaeso reads." });
    expect(parsePricesCsv(head, NOW).problem).toEqual({ line: 2, message: "The file names its columns but holds no prices." });
    expect(parsePricesCsv(`${head}\nopenai,gpt-4o,2,,\n,gpt-4o,1,,`, NOW).problem).toEqual({ line: 3, message: "This line names no provider." });
    expect(parsePricesCsv(`${head}\nopenai,gpt-4o,"2,5",,`, NOW).problem).toEqual({
      line: 2,
      message: "`input_price` is 2,5; prices are decimal amounts, like 3.00.",
    });
    expect(parsePricesCsv(`${head}\nopenai,,,eighty,`, NOW).problem?.message).toBe("`percent` is eighty; write a number such as 80.");
    expect(parsePricesCsv(`${head}\nopenai,,,80,soon`, NOW).problem?.message).toBe("`starts_at` is soon; write a time such as 2027-01-01T00:00:00Z.");
    const many = [head, ...Array.from({ length: 501 }, () => "openai,,,80,")].join("\n");
    expect(parsePricesCsv(many, NOW).problem?.message).toBe("A file holds up to 500 prices; split it.");
  });

  it("leave lines that repeat a price the project has, and keep the long-prompt and unit prices set through the API", () => {
    const tiers = [{ above: 200000, input_price: "6", output_price: "22.5" }];
    const known = [
      row({
        current: version({
          prices: { input_price: "2.10", output_price: "8", currency: "EUR", price_tiers: tiers } as unknown as NonNullable<PriceVersionView["prices"]>,
          note: "Contract",
        }),
      }),
    ];
    const exported = pricesCsv(known);
    expect(parsePricesCsv(exported, NOW, known)).toEqual({ sets: [], lines: [], unchanged: 1, problem: null });

    const changed = exported.replace(",2.10,", ",2.00,");
    expect(parsePricesCsv(changed, NOW, known).sets).toEqual([
      {
        provider: "openai",
        model_id: "gpt-4o",
        prices: { input_price: "2.00", output_price: "8", currency: "EUR", price_tiers: tiers },
        note: "Contract",
      },
    ]);
    const dollars = exported.replace(",2.10,", ",2.00,").replace(",EUR,", ",USD,");
    expect(parsePricesCsv(dollars, NOW, known).sets[0]?.prices).toEqual({ input_price: "2.00", output_price: "8", currency: "USD" });
  });

  it("keep the price per web search, also of a price without token prices in another currency", () => {
    const search = [{ per: "search", of: "input", usd: "0.01" }];
    const known = [
      row({ current: version({ prices: { input_price: "2", unit_prices: search } }) }),
      row({ model_id: "gpt-4o-mini", current: version({ model_id: "gpt-4o-mini", percent: "80", prices: { unit_prices: search, currency: "EUR" } }) }),
      row({ model_id: "gpt-5", current: version({ model_id: "gpt-5", prices: { unit_prices: search } }) }),
    ];
    const exported = pricesCsv(known);
    expect(exported, "a line can't say what only the API or the dialog sets").not.toContain("gpt-5");
    expect(parsePricesCsv(exported, NOW, known)).toEqual({ sets: [], lines: [], unchanged: 2, problem: null });
    const changed = parsePricesCsv("provider,model_id,percent,input_price\nopenai,gpt-4o,,3\nopenai,gpt-4o-mini,70,\n", NOW, known);
    expect(changed.sets).toEqual([
      { provider: "openai", model_id: "gpt-4o", prices: { input_price: "3", unit_prices: search, currency: "USD" } },
      { provider: "openai", model_id: "gpt-4o-mini", percent: "70", prices: { unit_prices: search, currency: "EUR" } },
    ]);
  });

  it("leave a provider's own percentage alone when the file repeats it, and take a new one", () => {
    const known = [row({ model_id: null, current: version({ model_id: null, percent: "90" }) })];
    const exported = pricesCsv(known);
    expect(parsePricesCsv(exported, NOW, known)).toEqual({ sets: [], lines: [], unchanged: 1, problem: null });
    expect(parsePricesCsv(exported.replace(",90,", ",85,"), NOW, known).sets).toEqual([{ provider: "openai", percent: "85" }]);
  });

  it("name a line by its place in the file, past empty lines and line breaks in quotes", () => {
    const text = 'provider,model_id,percent,note\n\nopenai,gpt-4o,80,"two\nlines"\n\nopenai,gpt-4o-mini,eighty,\n';
    expect(parsePricesCsv(text, NOW).problem).toEqual({ line: 6, message: "`percent` is eighty; write a number such as 80." });
    const ok = "provider,model_id,percent\n\nopenai,gpt-4o,80\n\nopenai,gpt-4o-mini,90\n";
    expect(parsePricesCsv(ok, NOW).lines).toEqual([3, 5]);
  });

  it("leave removals out of the file, and import a line again unless it repeats the version from the same start exactly", () => {
    const start = "2026-12-01T00:00:00Z";
    const kept = version({ starts_at: start, prices: { input_price: "2", currency: "EUR" }, percent: "80", note: "Contract" });
    const known = [
      row({ current: kept, scheduled: [version({ id: "price_09", starts_at: "2027-01-01T00:00:00Z", removed: true })] }),
      row({ model_id: "gpt-4o-mini", current: null, scheduled: [version({ model_id: "gpt-4o-mini", starts_at: "2027-02-01T00:00:00Z", percent: "70" })] }),
    ];
    const text = pricesCsv(known);
    expect(text.trim().split("\n")).toHaveLength(3);
    expect(text).not.toContain("2027-01-01T00:00:00Z");
    const head = "provider,model_id,starts_at,percent,currency,input_price,note";
    const parse = (line: string) => parsePricesCsv(`${head}\n${line}\n`, NOW, known);
    expect(parse(`openai,gpt-4o,${start},80.0,eur,2.00,Contract`).unchanged).toBe(1);
    expect(parse(`openai,gpt-4o-mini,2027-02-01T00:00:00,70,,,`).unchanged).toBe(1);
    for (const changed of [
      `openai,gpt-4o,,80,EUR,2,Contract`,
      `openai,gpt-4o,2026-12-02T00:00:00Z,80,EUR,2,Contract`,
      `openai,gpt-4o,${start},90,EUR,2,Contract`,
      `openai,gpt-4o,${start},80,EUR,2,Other`,
      `openai,gpt-4o,${start},80,EUR,3,Contract`,
      `openai,gpt-4o,${start},80,USD,2,Contract`,
      `openai,gpt-4o,${start},80,,,Contract`,
      `openai,gpt-4o-mini,2027-01-01T00:00:00Z,,,,`,
    ])
      expect(parse(changed).unchanged, changed).toBe(0);
    expect(parse(`openai,gpt-4o-mini,2027-03-01T00:00:00,70,,,`).sets[0]?.starts_at).toBe("2027-03-01T00:00:00.000Z");
  });

  it("start a line with a past start time now, and take a byte order mark and a lowercase currency", () => {
    const parsed = parsePricesCsv("﻿provider,model_id,input_price,currency,starts_at\nopenai,gpt-4o,1,eur,2020-01-01T00:00:00Z\n", NOW);
    expect(parsed.sets).toEqual([{ provider: "openai", model_id: "gpt-4o", prices: { input_price: "1", currency: "EUR" } }]);
  });
});
