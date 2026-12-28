import { describe, expect, it } from "vitest";
import { softBreaks } from "./soft-breaks.js";

describe("where a long word may break", () => {
  it.each([
    ["anthropic/claude-haiku-5-5", ["anthropic/", "claude-", "haiku-", "5-", "5"]],
    ["createProjectKey", ["create", "Project", "Key"]],
    ["https://example.com/v1/chat", ["https://", "example.", "com/", "v1/", "chat"]],
    ["-leading-hyphen", ["-leading-", "hyphen"]],
    ["short-word", ["short-word"]],
  ])("breaks %s after its separators and between its words", (word, parts) => expect(softBreaks(word)).toEqual(parts));

  it("reads a line of nothing but separators at once, as a log writes them", () => {
    const start = performance.now();
    for (const mark of ["-", "=", "_", "/"]) softBreaks(mark.repeat(100_000));
    expect(performance.now() - start).toBeLessThan(500);
  });
});
