import { describe, expect, it } from "vitest";
import { isolated } from "./unseen";

describe("a name inside a plain sentence", () => {
  it("is set apart only when its letters run from right to left", () => {
    expect(isolated("Claude Code")).toBe("Claude Code");
    expect(isolated("数据助手 😀")).toBe("数据助手 😀");
    expect(isolated("עוזר 2")).toBe("\u2068עוזר 2\u2069");
    expect(isolated("مساعد")).toBe("\u2068مساعد\u2069");
  });
});
