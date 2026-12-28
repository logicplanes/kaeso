import { describe, expect, it } from "vitest";
import { claimsOf, firstSentence, hasUnseen, nameParts, whatItDoes, withUnseen } from "./tool-text";

const ARGS = '\n\nArgs:\n    site_url: Exact property (e.g. "https://example.com/"). Domain properties cover all.\n    limit: How many (default: 10)';

describe("a tool's first sentence", () => {
  it.each([
    [`Inspect multiple URLs in batch (within API limits).\n\nURLs are inspected concurrently.${ARGS}`, "Inspect multiple URLs in batch (within API limits)."],
    [`Check for specific indexing issues across multiple URLs. Args: site_url: Exact`, "Check for specific indexing issues across multiple URLs."],
    ["Finds posts, e.g. by a person. Use it often.", "Finds posts, e.g. by a person."],
    ["Finds posts, e.g. Ada's own. Use it often.", "Finds posts, e.g. Ada's own."],
    ["Runs version 2.5 of the model! Then stops.", "Runs version 2.5 of the model!"],
    ["Lists files (one. Two. Three) by name. Next", "Lists files (one. Two. Three) by name."],
    ["Reads a page\nand its links", "Reads a page and its links"],
    ["搜索网页。返回结果。", "搜索网页。"],
    ["Get U.S. weather by city. More", "Get U.S. weather by city."],
    ["Counts U.S. Census records. More", "Counts U.S. Census records."],
    ["Posts a message to X. Counts against the limit.", "Posts a message to X."],
    ["Returns: a list", ""],
    ["Parameters: none", ""],
    ["## Usage: call it", ""],
    ["", ""],
    ["   ", ""],
    [null, ""],
    ["<b>Bold</b> [link](https://example.com). Rest", "<b>Bold</b> [link](https://example.com)."],
  ])("%j", (description, sentence) => expect(firstSentence(description)).toBe(sentence));

  it("is always a piece of what the server wrote", () => {
    const text = `Submit a new sitemap or resubmit an existing one to Google.${ARGS}`;
    expect(text).toContain(firstSentence(text));
  });

  it("stands without its full stop in a list, and gives way to the title, then to nothing", () => {
    expect(whatItDoes({ name: "a", title: "A title", description: "Does it. And more." })).toBe("Does it");
    expect(whatItDoes({ name: "a", title: "A title", description: "Waits…" })).toBe("Waits…");
    expect(whatItDoes({ name: "a", title: "A title", description: "Waits..." })).toBe("Waits...");
    expect(whatItDoes({ name: "a", title: " A title ", description: "Args:\n  x: y" })).toBe("A title");
    expect(whatItDoes({ name: "a", title: null, description: "" })).toBeUndefined();
  });
});

it("parts a name for clients from its server's prefix, unless the name had to be cut", () => {
  expect(nameParts("search_console__list", "search-console")).toEqual({ prefix: "search_console__", name: "list" });
  expect(nameParts("other__list", "search-console")).toEqual({ prefix: "", name: "other__list" });
  expect(nameParts("x__", "x")).toEqual({ prefix: "", name: "x__" });
});

describe("what a server claims", () => {
  const ids = (annotations: unknown) => claimsOf(annotations).map((c) => c.id);
  it("never calls a tool harmless because a hint is missing", () => {
    for (const nothing of [null, undefined, {}, "x", { readOnlyHint: "yes" }, []]) expect(ids(nothing)).toEqual(["unsaid"]);
    expect(ids({ readOnlyHint: false })).toEqual(["unsaid"]);
    expect(claimsOf({ readOnlyHint: false })[0]?.means).toMatch(/doesn't say whether it deletes/);
    expect(ids({ openWorldHint: true })).toEqual(["unsaid", "open_world"]);
  });
  it("puts what can destroy first, also where the server says that it only reads", () => {
    expect(ids({ readOnlyHint: true, destructiveHint: true, idempotentHint: true, openWorldHint: false })).toEqual([
      "destructive",
      "read_only",
      "idempotent",
      "closed_world",
    ]);
    expect(claimsOf({ destructiveHint: true }).map((c) => c.warns)).toEqual([true]);
  });
  it("tells adding from changing", () => {
    expect(ids({ destructiveHint: false, idempotentHint: false })).toEqual(["additive", "repeats"]);
    expect(ids({ readOnlyHint: true, idempotentHint: false })).toEqual(["read_only"]);
  });
});

describe("characters nobody sees", () => {
  it("are written out, wherever a tool's words are shown", () => {
    expect(withUnseen("a\u202eb\u200b\u{e0041}\u0007")).toBe("a[U+202E]b[U+200B][U+E0041][U+0007]");
    expect(whatItDoes({ name: "a", description: "Reads\u200b files. More" })).toBe("Reads[U+200B] files");
    expect(whatItDoes({ name: "a", title: "T\u2066", description: "" })).toBe("T[U+2066]");
  });
  it("leaves line breaks, tabs and the joiners some scripts and emoji need", () => {
    const text = "a\n\tb\r\n \u0645\u06cc\u200c\u062e \u{1f469}\u200d\u{1f4bb} so\u00adft";
    expect(withUnseen(text)).toBe(text);
    expect(hasUnseen(text)).toBe(false);
    expect(hasUnseen("\ufeffa")).toBe(true);
  });
});
