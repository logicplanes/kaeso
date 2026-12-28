import { describe, expect, it } from "vitest";
import { render } from "@testing-library/react";
import { finishBlock } from "./unfinished.js";
import { Markdown } from "./markdown.js";

const end = (raw: string) => finishBlock({ type: "paragraph", raw });

describe("the end of a text that is still being written", () => {
  it.each([
    ["The **retry", "The **retry**"],
    ["The **retry loop*", "The **retry loop**"],
    ["The **retry** loop", "The **retry** loop"],
    ["The **", "The "],
    ["A limit of *60 a", "A limit of *60 a*"],
    ["**Bold with *more", "**Bold with *more***"],
    ["Set `rpm", "Set `rpm`"],
    ["Set `", "Set "],
    ["**Set `rpm", "**Set `rpm`**"],
    ["Set `a*b` and", "Set `a*b` and"],
    ["See [the usage", "See the usage"],
    ["See [the usage page]", "See the usage page"],
    ["See [the usage page](https://kaeso.exa", "See the usage page"],
    ["See [the page](https://kaeso.example.com/docs) now", "See [the page](https://kaeso.example.com/docs) now"],
    ["~~old", "~~old~~"],
  ])("closes the marks in %j", (raw, shown) => expect(end(raw)).toBe(shown));

  it.each(["2 * 3", "max_output_tokens", "5*3 and", "Two ways out:", "It costs $5."])("leaves %j as it is", (raw) => expect(end(raw)).toBe(raw));

  it.each([
    ["Three things:\n-", "Three things:"],
    ["Three things:\n1.", "Three things:"],
    ["- one\n- two\n-", "- one\n- two"],
    ["Text\n#", "Text"],
    ["As numbers:\n| Model | Err", "As numbers:"],
    ["| Model | Errors |\n|---|-", ""],
  ])("lets a line of marks alone wait for its first word: %j", (raw, shown) => expect(end(raw)).toBe(shown));

  it("leaves code alone, also in a list", () => {
    const raw = "1. Run it:\n\n   ```sh\n   echo **";
    expect(finishBlock({ type: "list", raw })).toBe(raw);
  });

  it("never shows a mark while a reply arrives, and makes no heading of a line before a list", () => {
    const reply =
      "Most were **429s** from the *project*, set by `rpm`:\n- one **way**\n- see [the page](https://kaeso.example.com/docs)\n\n| Model | Errors |\n|---|--:|\n| fast | 12 |\n\n1. Raise it.\n\nDone.";
    const { container, rerender } = render(<Markdown text="" streaming />);
    for (let i = 1; i <= reply.length; i++) {
      rerender(<Markdown text={reply.slice(0, i)} streaming />);
      const seen = [...container.querySelectorAll("p, li, td, th")].map((el) => el.textContent.replace(/^- /, "")).join("\n");
      expect(seen, reply.slice(Math.max(0, i - 12), i)).not.toMatch(/[*`[\]|]/);
      expect(container.querySelector("h1, h2, h3, h4"), reply.slice(0, i)).toBeNull();
    }
    const live = container.innerHTML;
    rerender(<Markdown text={reply} />);
    expect(container.innerHTML).toBe(live);
  });

  it.each([
    ["spaces before a word", `${" ".repeat(100_000)}x`],
    ["spaces after a line", `One\n${" ".repeat(100_000)}two`],
    ["quoted spaces", `>${" \t>".repeat(33_000)}x`],
    ["marks", `${"*".repeat(100_000)}x`],
    ["marks and spaces", `${"* ".repeat(50_000)}x`],
    ["ticks", `${"`".repeat(99_999)}x`],
    ["brackets", `${"[".repeat(100_000)}x`],
  ])("ends a very long run of %s at once, whatever a model writes", (_, raw) => {
    const start = performance.now();
    finishBlock({ type: "paragraph", raw });
    expect(performance.now() - start).toBeLessThan(250);
  });
});
