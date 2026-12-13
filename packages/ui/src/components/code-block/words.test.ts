import { describe, expect, it } from "vitest";
import { softBreaks, splitWords } from "./words.js";

describe("splitWords", () => {
  it("keeps a line's closing backslash with the word before it", () => {
    expect(splitWords([{ content: '  -H "content-type: application/json" \\', className: "" }])).toEqual([
      "  ",
      [{ content: "-H", className: "" }],
      " ",
      [{ content: '"content-type:', className: "" }],
      " ",
      [
        { content: 'application/json"', className: "" },
        { content: " ", className: "" },
        { content: "\\", className: "" },
      ],
    ]);
    expect(splitWords([{ content: "\\", className: "" }])).toEqual([[{ content: "\\", className: "" }]]);
    expect(splitWords([{ content: "a \\ b", className: "" }])).toEqual([
      [{ content: "a", className: "" }],
      " ",
      [{ content: "\\", className: "" }],
      " ",
      [{ content: "b", className: "" }],
    ]);
  });

  it("joins a word's highlighted parts and keeps the spaces between words as they are", () => {
    expect(
      splitWords([
        { content: "KAESO_URL", className: "text-code-variable" },
        { content: "=https://kaeso.example.com  ", className: "" },
        { content: "kaeso", className: "text-code-function" },
        { content: "\tup", className: "" },
      ]),
    ).toEqual([
      [
        { content: "KAESO_URL", className: "text-code-variable" },
        { content: "=https://kaeso.example.com", className: "" },
      ],
      "  ",
      [{ content: "kaeso", className: "text-code-function" }],
      "\t",
      [{ content: "up", className: "" }],
    ]);
  });

  it("joins spaces that span parts and leaves an empty line empty", () => {
    expect(
      splitWords([
        { content: "a ", className: "x" },
        { content: " b", className: "y" },
      ]),
    ).toEqual([[{ content: "a", className: "x" }], "  ", [{ content: "b", className: "y" }]]);
    expect(splitWords([{ content: "", className: "" }])).toEqual([]);
  });
});

describe("softBreaks", () => {
  it("breaks a long word after its separators and between camel-case parts, never inside a name", () => {
    expect(softBreaks("https://kaeso.example.com/v1/responses")).toEqual(["https://", "kaeso.", "example.", "com/", "v1/", "responses"]);
    expect(softBreaks("KAESO_STREAMS_KEEPALIVE_INTERVAL:")).toEqual(["KAESO_", "STREAMS_", "KEEPALIVE_", "INTERVAL:"]);
    expect(softBreaks("CreateChatCompletionRequest")).toEqual(["Create", "Chat", "Completion", "Request"]);
  });

  it("leaves a short word whole", () => {
    expect(softBreaks("-H")).toEqual(["-H"]);
    expect(softBreaks("a.b/c")).toEqual(["a.b/c"]);
  });
});
