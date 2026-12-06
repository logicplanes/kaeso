import { describe, expect, it } from "vitest";
import type { SearchEntry, SearchSection } from "~/markdown/ast";
import { search, snippet, terms } from "./search-rank";

const section = (label: string, text: string, more = "", level = 2): SearchSection => ({
  id: label.toLowerCase().replace(/ /g, "-"),
  label,
  level,
  text,
  more,
});
const entry = (path: string, title: string, description: string, sections: SearchSection[] = []): SearchEntry => ({ path, title, description, sections });
const index = [
  entry("/", "Kaeso documentation", "Guides and reference.", [section("", "Kaeso is a gateway with keys and limits.")]),
  entry("/guides/budgets", "Budgets", "Spending limits for keys.", [section("Monthly budgets", "A budget caps what a project spends in a month.")]),
  entry("/guides/keys", "Keys", "Create a key for an app.", [
    section("Create a key", "Open API keys and choose Create key."),
    section("Rate limits", "A key's rate limit counts its requests per minute; past it, Kaeso answers 429."),
    section("Expiry", "A key can expire after a date you choose.", "kaeso_key_expiry"),
  ]),
  entry("/reference/settings", "Settings", "Every setting of an install.", [section("KAESO_LISTEN", "The address of the model API.", "", 4)]),
];
const paths = (hits: { path: string; id?: string }[]) => hits.map((h) => `${h.path}${h.id ? `#${h.id}` : ""}`);

describe("search", () => {
  it("lists pages a title names before pages a description names", () => {
    expect(paths(search(index, "keys").pages)).toEqual(["/guides/keys", "/guides/budgets"]);
  });

  it("finds a heading by its words, with a line of its text and its page beside it", () => {
    const { headings } = search(index, "rate limit");
    expect(paths(headings)).toEqual(["/guides/keys#rate-limits"]);
    expect(headings[0]).toMatchObject({
      label: "Rate limits",
      hint: "Keys",
      snippet: "A key's rate limit counts its requests per minute; past it, Kaeso answers 429.",
    });
  });

  it("finds a parameter entry by its exact name first", () => {
    expect(paths(search(index, "kaeso_listen").headings)).toEqual(["/reference/settings#kaeso_listen"]);
  });

  it("finds a section by words in its text, at its heading, and the opening of a page that no title names", () => {
    const { text } = search(index, "requests per minute");
    expect(paths(text)).toEqual(["/guides/keys#rate-limits"]);
    expect(paths(search(index, "gateway").text)).toEqual(["/"]);
    expect(paths(search(index, "kaeso_key_expiry").text)).toEqual(["/guides/keys#expiry"]);
  });

  it("finds a page or heading that holds some of the words when its text holds the rest, below full matches", () => {
    const found = search(index, "key expiry");
    expect(paths(found.headings)).toEqual(["/guides/keys#expiry"]);
    expect(found.headings[0]?.score).toBeLessThan(70);
    expect(paths(search(index, "budget key").pages)).toEqual(["/guides/budgets"]);
  });

  it("allows one typo in a longer word when nothing matches exactly", () => {
    expect(paths(search(index, "budgts").pages)).toEqual(["/guides/budgets"]);
    expect(paths(search(index, "monthly budgts").headings)).toEqual(["/guides/budgets#monthly-budgets"]);
    expect(search(index, "zzzzz")).toMatchObject({ pages: [], headings: [], text: [] });
  });

  it("matches a Latin word at the start of a word only, and Chinese anywhere", () => {
    const words = [entry("/a", "Generate a key", "Unlimited keys."), entry("/b", "速率限制", "每个密钥的速率限制。")];
    expect(paths(search(words, "rate").pages)).toEqual([]);
    expect(paths(search(words, "limit").pages)).toEqual([]);
    expect(paths(search(words, "限制").pages)).toEqual(["/b"]);
  });

  it("matches the plural and the singular of a word alike", () => {
    expect(terms("Rate Limits")).toEqual(["rate", "limit"]);
    expect(terms("policies class")).toEqual(["polic", "class"]);
    expect(paths(search(index, "budget").pages)).toEqual(["/guides/budgets"]);
  });
});

describe("snippet", () => {
  it("starts a little before the first word searched, at a word, and marks what it leaves out", () => {
    const text = `${"Lorem ipsum dolor sit amet. ".repeat(4)}The gateway answers 429 when a key's rate limit is reached, and the console shows it in the request log.`;
    const line = snippet(text, ["rate"], 80);
    expect(line.startsWith("…")).toBe(true);
    expect(line).toContain("rate limit");
    expect(line.endsWith("…")).toBe(true);
    expect(snippet("Short text.", ["text"])).toBe("Short text.");
  });

  it("cuts Chinese text without looking for spaces", () => {
    const text = `${"网关".repeat(40)}速率限制每分钟计数`;
    expect(snippet(text, ["速率"], 20)).toMatch(/^…网关.*速率限制/);
  });
});
