import { describe, expect, it } from "vitest";
import { csvText } from "./csv";

describe("CSV", () => {
  it("is read by a spreadsheet as written, and a name that starts like a formula stays text", () => {
    expect(
      csvText([
        ["Name, full", "Requests", "Cost"],
        ['Say "hi"', 1, "3"],
        ["-1 or @me", 3, null],
        ["line\nbreak", 2, undefined],
      ]),
    ).toBe('"Name, full",Requests,Cost\r\n"Say ""hi""",1,3\r\n\'-1 or @me,3,\r\n"line\nbreak",2,\r\n');
  });
});
