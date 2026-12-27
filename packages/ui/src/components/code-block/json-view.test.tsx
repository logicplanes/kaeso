import { describe, expect, it, vi } from "vitest";
import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { JsonView } from "./json-view.js";

const body = {
  model: "gpt-5",
  stream: true,
  temperature: 0.2,
  user: null,
  messages: [{ role: "user", content: "Summarise the checkout logs" }],
};

describe("JsonView", () => {
  it("shows every kind of value and collapses below the default depth", () => {
    render(<JsonView value={body} defaultDepth={1} />);
    const view = screen.getByLabelText("JSON");
    expect(view).toHaveTextContent('"model": "gpt-5"');
    expect(view).toHaveTextContent('"stream": true');
    expect(view).toHaveTextContent('"temperature": 0.2');
    expect(view).toHaveTextContent('"user": null');
    expect(screen.getByRole("treeitem", { name: /"messages"/ })).toHaveTextContent('"messages": [ {…} ]1 item');
  });

  it("draws names in grey and what they say in ink, numbers and constants in their colour", () => {
    const { container } = render(<JsonView value={body} defaultDepth={1} />);
    expect(container.firstChild).toHaveClass("text-code-punctuation");
    expect(screen.getByText('"gpt-5"')).toHaveClass("text-fg");
    for (const constant of ["true", "0.2", "null"]) expect(screen.getByText(constant)).toHaveClass("text-code-constant");
  });

  it("opens and closes a branch with a press anywhere on its row, and counts keys", async () => {
    render(<JsonView value={{ usage: { input: 12, output: 40 } }} defaultDepth={0} surface="plain" />);
    const root = screen.getByRole("treeitem");
    expect(root).toHaveTextContent('{ "usage": {…} }1 key');
    await userEvent.click(root);
    const usage = screen.getByRole("treeitem", { name: /"usage"/ });
    expect(usage).toHaveTextContent('"usage": { "input": 12, "output": 40 }2 keys');
    await userEvent.click(screen.getByText("2 keys"));
    expect(usage).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("treeitem", { name: /"input"/ })).toHaveTextContent('"input": 12,');
  });

  it("leaves a row as it is when the press was for marking its words", async () => {
    render(<JsonView value={{ usage: { input: 12 } }} defaultDepth={2} />);
    const usage = screen.getByRole("treeitem", { name: /"usage"/ });
    const marked = vi.spyOn(window, "getSelection").mockReturnValue({ isCollapsed: false } as Selection);
    await userEvent.click(usage);
    marked.mockRestore();
    expect(usage).toHaveAttribute("aria-expanded", "true");
  });

  it("says what a folded branch begins with, cutting long texts and leaving out what comes after the sixth", () => {
    render(<JsonView value={[{ role: "user", content: "x".repeat(80), none: null, list: [], map: {}, sub: [1], more: 1 }]} defaultDepth={1} />);
    expect(screen.getAllByRole("treeitem")[1]).toHaveTextContent(
      `0: { "role": "user", "content": "${"x".repeat(60)}…", "none": null, "list": [], "map": {}, "sub": […], … }7 keys`,
    );
  });

  it("has nothing to open where nothing is inside", () => {
    render(<JsonView value={{ metadata: {}, tools: [] }} />);
    for (const [name, text] of [
      [/"metadata"/, '"metadata": {},'],
      [/"tools"/, '"tools": []'],
    ] as const) {
      const row = screen.getByRole("treeitem", { name });
      expect(row).toHaveTextContent(text);
      expect(row).not.toHaveAttribute("aria-expanded");
    }
  });

  it("writes texts as JSON does, with a line break made as well", () => {
    render(<JsonView value={{ text: 'Say "hi"\n\tC:\\new' }} />);
    const row = screen.getByRole("treeitem", { name: /"text"/ });
    expect(row).toHaveTextContent('"text": "Say \\"hi\\"\\n\\t C:\\\\new"');
    expect(row.querySelectorAll("br")).toHaveLength(1);
  });

  it("starts a very long text folded, says how long it is, and opens it", async () => {
    const text = Array.from({ length: 30 }, (_, i) => `Rule ${i + 1}.`).join("\n");
    render(<JsonView value={{ system: text, short: "x" }} />);
    const row = screen.getByRole("treeitem", { name: /"system"/ });
    expect(row).toHaveAttribute("aria-expanded", "false");
    expect(row).toHaveTextContent('"system": "Rule 1.\\nRule 2.\\nRule 3.\\nRule 4.…", 260 characters');
    await userEvent.click(row);
    expect(row).toHaveTextContent("Rule 30.");
    expect(row).not.toHaveTextContent("characters");
  });

  it("is one tab stop that the arrow keys walk, opening, closing and climbing back to the parent", async () => {
    const user = userEvent.setup();
    render(
      <>
        <JsonView value={{ usage: { input: 12, output: 40 }, model: "gpt-5" }} defaultDepth={1} />
        <button type="button">After</button>
      </>,
    );
    await user.tab();
    const root = screen.getAllByRole("treeitem")[0]!;
    expect(root).toHaveFocus();
    expect(root).toHaveAttribute("aria-level", "1");
    await user.keyboard("{ArrowDown}");
    const usage = screen.getByRole("treeitem", { name: /"usage"/ });
    expect(usage).toHaveFocus();
    expect(usage).toHaveAttribute("aria-expanded", "false");
    await user.keyboard("{ArrowRight}");
    expect(usage).toHaveAttribute("aria-expanded", "true");
    await user.keyboard("{ArrowRight}");
    expect(screen.getByRole("treeitem", { name: /"input"/ })).toHaveFocus();
    await user.keyboard("{ArrowLeft}");
    expect(usage).toHaveFocus();
    await user.keyboard("{ArrowLeft}");
    expect(usage).toHaveAttribute("aria-expanded", "false");
    await user.keyboard("{End}");
    expect(screen.getByRole("treeitem", { name: /"model"/ })).toHaveFocus();
    await user.tab();
    expect(screen.getByRole("button", { name: "After" })).toHaveFocus();
    await user.tab({ shift: true });
    expect(screen.getByRole("treeitem", { name: /"model"/ })).toHaveFocus();
  });

  it("marks the query everywhere in keys, texts and numbers, and opens what has it", async () => {
    const user = userEvent.setup();
    const value = { order: 4471, messages: [{ content: "Order 4471, not order 4472" }], metadata: { team: "checkout" } };
    const marks = () => [...document.querySelectorAll("mark")].map((m) => m.textContent);
    const { rerender } = render(<JsonView value={value} defaultDepth={1} />);
    expect(screen.queryByRole("treeitem", { name: /"content"/ })).not.toBeInTheDocument();
    rerender(<JsonView value={value} defaultDepth={1} query="ORDER" />);
    expect(marks()).toEqual(["order", "Order", "order"]);
    expect(screen.getByRole("treeitem", { name: /"metadata"/ })).toHaveAttribute("aria-expanded", "false");
    rerender(<JsonView value={value} defaultDepth={1} query="4471" />);
    expect(marks()).toEqual(["4471", "4471"]);
    await user.click(screen.getByRole("treeitem", { name: /"messages"/ }));
    expect(marks()).toEqual(["4471"]);
    rerender(<JsonView value={value} defaultDepth={1} query="447" />);
    expect(marks()).toHaveLength(3);
    rerender(<JsonView value={value} defaultDepth={1} />);
    expect(screen.getByRole("treeitem", { name: /"messages"/ })).toHaveAttribute("aria-expanded", "false");
  });

  it("copies a row's value or its path, the first row all of it, and says so", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    const value = { ...body, "x-team": { "a b": 1 } };
    render(<JsonView value={value} defaultDepth={3} />);
    const copied = () => navigator.clipboard.readText();
    const press = async (row: HTMLElement, name: RegExp) => {
      await user.hover(row);
      await user.click(within(row).getByRole("button", { name, hidden: true }));
    };
    const content = screen.getByRole("treeitem", { name: /"content"/ });
    expect(content.querySelector("button")).toBeNull();
    await press(content, /^Copy path/);
    expect(await copied()).toBe("messages[0].content");
    await act(() => vi.advanceTimersByTimeAsync(60));
    expect(screen.getByRole("status")).toHaveTextContent("Path copied");
    await press(content, /^Copy value/);
    expect(await copied()).toBe("Summarise the checkout logs");
    await press(screen.getByRole("treeitem", { name: /"a b"/ }), /^Copy path/);
    expect(await copied()).toBe('["x-team"]["a b"]');
    await press(screen.getAllByRole("treeitem")[0]!, /^Copy JSON/);
    expect(await copied()).toBe(JSON.stringify(value, null, 2));
    vi.useRealTimers();
  });

  it("copies by keyboard: the value, with Alt the path, and marked words as the browser does", async () => {
    const user = userEvent.setup();
    render(<JsonView value={body} defaultDepth={3} />);
    screen.getByRole("treeitem", { name: /"model"/ }).focus();
    await user.keyboard("{Control>}c{/Control}");
    expect(await navigator.clipboard.readText()).toBe("gpt-5");
    await user.keyboard("{Control>}{Alt>}c{/Alt}{/Control}");
    expect(await navigator.clipboard.readText()).toBe("model");
    const marked = vi.spyOn(window, "getSelection").mockReturnValue({ isCollapsed: false } as Selection);
    const copy = new KeyboardEvent("keydown", { key: "c", metaKey: true, bubbles: true, cancelable: true });
    act(() => void document.activeElement!.dispatchEvent(copy));
    marked.mockRestore();
    expect(copy.defaultPrevented).toBe(false);
    expect(await navigator.clipboard.readText()).toBe("model");
  });
});

describe("JsonView tab stop", () => {
  it("moves the tab stop to a branch folded by a press while a row inside it had it", async () => {
    const user = userEvent.setup();
    render(
      <>
        <button type="button">Before</button>
        <JsonView value={{ usage: { input: 12, output: 40 }, model: "gpt-5" }} defaultDepth={2} />
      </>,
    );
    screen.getByRole("treeitem", { name: /"output"/ }).focus();
    const usage = screen.getByRole("treeitem", { name: /"usage"/ });
    await user.click(usage);
    expect(usage).toHaveAttribute("aria-expanded", "false");
    screen.getByRole("button", { name: "Before" }).focus();
    await user.tab();
    expect(usage).toHaveFocus();
  });

  it("moves the tab stop to the root when the row that had it is gone from a new value", async () => {
    const user = userEvent.setup();
    const { rerender } = render(
      <>
        <button type="button">Before</button>
        <JsonView value={{ usage: { input: 12 } }} defaultDepth={2} />
      </>,
    );
    screen.getByRole("treeitem", { name: /"input"/ }).focus();
    rerender(
      <>
        <button type="button">Before</button>
        <JsonView value={{ model: "gpt-5" }} defaultDepth={2} />
      </>,
    );
    screen.getByRole("button", { name: "Before" }).focus();
    await user.tab();
    expect(screen.getAllByRole("treeitem")[0]).toHaveFocus();
  });
});

describe("JsonView keys", () => {
  it("opens and closes with Enter and Space and walks back up", async () => {
    const user = userEvent.setup();
    render(<JsonView value={{ a: { b: 1 }, c: [1, 2] }} defaultDepth={1} />);
    await user.tab();
    await user.keyboard("{End}");
    const c = screen.getByRole("treeitem", { name: /"c"/ });
    expect(c).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(c).toHaveAttribute("aria-expanded", "true");
    await user.keyboard(" ");
    expect(c).toHaveAttribute("aria-expanded", "false");
    await user.keyboard("{ArrowUp}{Home}");
    expect(screen.getAllByRole("treeitem")[0]).toHaveFocus();
    await user.keyboard("{ArrowUp}x");
    expect(screen.getAllByRole("treeitem")[0]).toHaveFocus();
    await user.keyboard("{ArrowLeft}{ArrowLeft}");
    expect(screen.getAllByRole("treeitem")[0]).toHaveFocus();
  });
});
