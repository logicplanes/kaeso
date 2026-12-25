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

describe("what readers type", () => {
  const pages = [
    entry("/development/kpp/openai-embeddings", "OpenAI Embeddings", "How every field maps."),
    entry("/development/kpp/fields", "Fields", "How a stream maps.", [section("Streaming", "The encoder streams.")]),
    entry("/api/model-api", "Model API", "Call models, embeddings included.", [section("Streaming", "Ask for a stream.")]),
    entry("/console/account", "Account", "Your profile.", [
      section("Change your password", "Enter a new password."),
      section("Change your email", "Confirm the new address."),
    ]),
    entry("/get-started/from-litellm", "Move from LiteLLM", "Map its keys to Kaeso."),
    entry("/console/single-sign-on", "Single sign-on", "Sign in through your provider."),
  ];

  it("lists the guides before the pages for contributors", () => {
    expect(paths(search(pages, "embeddings").pages)).toEqual(["/api/model-api", "/development/kpp/openai-embeddings"]);
    expect(paths(search(pages, "streaming").headings)).toEqual(["/api/model-api#streaming", "/development/kpp/fields#streaming"]);
  });

  it("finds a page by another word for its title, as related once a page has the word itself", () => {
    expect(paths(search(pages, "migrate from litellm").pages)).toEqual(["/get-started/from-litellm"]);
    expect(paths(search(pages, "sso").pages)).toEqual(["/console/single-sign-on"]);
    const both = [entry("/a", "Upgrades", "New releases."), entry("/b", "Update the CLI", "The command.")];
    const found = search(both, "update");
    expect(paths(found.pages)).toEqual(["/b"]);
    expect(paths(found.related)).toEqual(["/a"]);
    expect(paths(search(both.slice(0, 1), "update").pages)).toEqual(["/a"]);
  });

  it("reads a question by the words that say what it is about", () => {
    expect(terms("How do I reset my password?")).toEqual(["reset", "password"]);
    expect(terms("how to")).toEqual(["how", "to"]);
    expect(terms("Wie ändere ich mein Passwort?", "de")).toEqual(["ändere", "passwort"]);
    expect(terms("kaeso limit")).toEqual(["kaeso", "limit"]);
    expect(terms("how to update kaeso")).toEqual(["update"]);
    expect(paths(search(pages, "how do I reset my password?").headings)[0]).toBe("/console/account#change-your-password");
  });

  it("finds Chinese words inside a phrase, and the words the pages use for them", () => {
    const zh = [entry("/zh-CN/console/account", "账户", "您的个人资料。", [section("更改密码", "输入新密码。")]), entry("/zh-CN/limits", "限额", "限制支出。")];
    expect(paths(search(zh, "忘记密码", "zh-CN").headings)).toEqual(["/zh-CN/console/account#更改密码"]);
    expect(paths(search(zh, "账户更改", "zh-CN").headings)).toEqual(["/zh-CN/console/account#更改密码"]);
    expect(paths(search(zh, "如何更改密码？", "zh-CN").headings)).toEqual(["/zh-CN/console/account#更改密码"]);
  });

  it("takes a word that only comes close beside a typed one, and as a whole word", () => {
    const some = [
      entry("/password", "Change your password", "Reset it under Security."),
      entry("/evals", "Evals", "Change a run."),
      entry("/log", "Changelog", "Releases."),
    ];
    expect(paths(search(some, "reset password").pages)).toEqual(["/password"]);
    expect(paths(search(some, "reset").pages)).toEqual(["/password"]);
    expect(paths(search([entry("/log", "Changelog", "Releases.")], "reset").pages)).toEqual([]);
  });

  it("reads Latin and Chinese letters in one word as two, and needs both", () => {
    const some = [entry("/helm", "Kubernetes", "使用 Helm 部署。"), entry("/else", "请求何时走 else", "部署。"), entry("/labs", "ElevenLabs API", "语音。")];
    expect(terms("Helm部署", "zh-CN")).toEqual(["helm", "部署"]);
    const found = search(some, "Helm部署", "zh-CN");
    expect(paths([...found.pages, ...found.headings, ...found.related])).toEqual(["/helm"]);
  });

  it("falls back to the pages and headings that hold the most of a longer query", () => {
    const { pages: found, headings } = search(pages, "litellm password teleport");
    expect(paths(found)).toEqual(["/get-started/from-litellm"]);
    expect(paths(headings)).toEqual(["/console/account#change-your-password"]);
    expect(search(pages, "teleport")).toMatchObject({ pages: [], headings: [], text: [] });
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
