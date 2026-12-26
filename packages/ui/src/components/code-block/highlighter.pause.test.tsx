import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import { CodeBlock } from "./code-block.js";
import { DiffView } from "./diff-view.js";
import { highlight, highlightNow, type CodeToken } from "./highlighter.js";

// Every look at the clock finds the time up, as on a machine where each pattern takes longer than a task may.
let clock = 0;
beforeEach(() => {
  vi.spyOn(performance, "now").mockImplementation(() => (clock += 1_000));
});
afterEach(() => vi.restoreAllMocks());

const text = (tokens: CodeToken[][] | null | undefined) => tokens?.map((line) => line.map((token) => token.content).join(""));

async function tasksOf(work: () => Promise<unknown>): Promise<number> {
  const timeouts = vi.spyOn(globalThis, "setTimeout");
  await work();
  const count = timeouts.mock.calls.length;
  timeouts.mockRestore();
  return count;
}

describe("highlighting on a slow machine", { timeout: 20_000 }, () => {
  it("gives the page its turn after every pattern a language readies, and colours the code all the same", async () => {
    const code = 'const key = "sk-kso";\n\nexport default key;';
    let tokens: CodeToken[][] | null = null;
    const tasks = await tasksOf(async () => {
      tokens = await highlight(code, "ts");
    });
    expect(tasks).toBeGreaterThan(100);
    expect(text(tokens)).toEqual(code.split("\n"));
    expect(tokens![0]).toContainEqual({ content: '"sk-kso"', className: "text-code-string" });
    expect(tokens![2]).toContainEqual({ content: "export", className: "text-code-keyword" });
  });

  it("keeps its colours when a language it can embed loads while it is stopped", async () => {
    vi.resetModules();
    const { highlight: reference } = await import("./highlighter.js");
    const code = "# Title\n\n> quote with `code`\n\n- one\n  - two *it*\n\nText [a](https://example.com)";
    await reference("a", "yaml");
    const expected = await reference(code, "markdown");
    vi.resetModules();
    const { highlight: fresh } = await import("./highlighter.js");
    await fresh("x", "markdown");
    const stopped = fresh(code, "markdown");
    for (let task = 0; task < 40; task++) await new Promise((resolve) => setTimeout(resolve));
    await fresh("a", "yaml");
    expect(await stopped).toEqual(expected);
  });

  it("has the first lines at once when later ones meet patterns no code has used", async () => {
    await highlight("local a = 1", "lua");
    const code = "local a = 1\nlocal b = [[long\nstring]]";
    const now = highlightNow(code, "lua");
    expect(now?.whole).toBe(false);
    expect(text(now?.tokens)).toEqual(["local a = 1"]);
    const all = await highlight(code, "lua");
    expect(text(all)).toEqual(code.split("\n"));
    expect(highlightNow(code, "lua")).toEqual({ tokens: all, whole: true });
  });

  it("keeps a terminal session's prompt and output apart when it stops in between", async () => {
    await highlight("$ ls", "shellsession");
    const code = '$ ls\nREADME.md\n$ echo "$HOME" | sort';
    expect(text(highlightNow(code, "shellsession")?.tokens)).toEqual(["$ ls", "README.md"]);
    expect(text(await highlight(code, "shellsession"))).toEqual(code.split("\n"));
  });

  it("draws the lines it has in colour and the rest plain, then all in colour", async () => {
    await highlight("x = 1", "python");
    const code = 'x = 1\ny = "two"';
    render(<CodeBlock code={code} lang="python" copy={false} />);
    expect(screen.getByText("1")).toHaveClass("text-code-constant");
    expect(screen.getByText('y = "two"')).not.toHaveAttribute("class", expect.stringContaining("text-code"));
    await act(() => highlight(code, "python"));
    expect(await screen.findByText('"two"')).toHaveClass("text-code-string");
  });

  it("does the same for the two sides of a diff", async () => {
    await highlight("[a]", "toml");
    render(<DiffView before={"[a]\nb = 1"} after={"[a]\nb = 2"} lang="toml" />);
    const group = screen.getByRole("group", { name: "Changes" });
    expect(group.querySelector(".text-code-type")).toHaveTextContent("a");
    expect(group.querySelector(".text-code-property")).toBeNull();
    await act(() => highlight("[a]\nb = 2", "toml"));
    await vi.waitFor(() => expect(group.querySelectorAll(".text-code-property")).toHaveLength(2));
  });
});
