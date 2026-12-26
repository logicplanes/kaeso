import { readFileSync } from "node:fs";
import { join } from "node:path";
import { createRef } from "react";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { icons } from "../../icons/vocabulary.js";
import { CommandPalette, type CommandGroup, type CommandItem } from "./command-palette.js";
import { CommandPalettePending } from "../command-palette-pending/command-palette-pending.js";
import { findCommands } from "./results.js";

function groups(onSelect = vi.fn()): CommandGroup[] {
  return [
    {
      label: "Go to",
      items: [
        { id: "logs", label: "Request logs", hint: "Every call", keywords: ["history"], shortcut: ["g", "l"], onSelect },
        { id: "keys", label: "API keys", onSelect },
      ],
    },
    {
      label: "Projects",
      items: [
        {
          id: "switch",
          label: "Switch project",
          children: [{ items: [{ id: "checkout", label: "Checkout", onSelect }] }],
        },
      ],
    },
  ];
}

describe("CommandPalette", () => {
  it("filters by every word of the query, across label, hint and keywords", async () => {
    render(<CommandPalette inline groups={groups()} />);
    await userEvent.type(screen.getByRole("combobox"), "history every");
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual([expect.stringContaining("Request logs")]);
  });

  it("ends a long name in an ellipsis before its hint, which keeps up to half the row also on a phone, and leaves shortcuts out of a palette as narrow as a phone", () => {
    render(
      <CommandPalette
        inline
        groups={[
          {
            label: "Find",
            items: [
              { id: "long", label: "Customer-facing retrieval-augmented generation platform for enterprise accounts", hint: "Project", shortcut: ["g", "o"] },
            ],
          },
        ]}
      />,
    );
    const option = screen.getByRole("option", { name: /Customer-facing/ });
    const hint = Array.from(option.querySelectorAll("span")).find((s) => s.textContent === ", Project");
    expect(hint).toHaveClass("shrink-0", "max-w-1/2", "truncate");
    expect(hint?.closest(".foot\\:hidden")).toBeNull();
    const keys = option.querySelector("kbd");
    expect(keys).not.toBeNull();
    expect(keys?.closest(".foot\\:hidden")).toBeInstanceOf(HTMLElement);
  });

  it("draws a result with a description on two lines: its label and hint, then the description, the searched words marked in both", () => {
    render(
      <CommandPalette
        inline
        query="rate limit"
        filter={false}
        groups={[
          {
            label: "On pages",
            items: [
              {
                id: "rates",
                label: "Rate limits",
                hint: "Limits and budgets",
                description: "A key's rate limit counts its requests per minute; generate a new key to reset it.",
                highlight: ["rate", "limit"],
              },
              { id: "budgets", label: "Budgets" },
            ],
          },
        ]}
      />,
    );
    const option = screen.getByRole("option", { name: /^Rate.*Limits and budgets.*counts its requests/ });
    expect(option.parentElement).toHaveStyle({ height: "52px" });
    const marked = [...option.querySelectorAll("[data-found]")].map((m) => m.textContent);
    expect(marked).toEqual(["Rate", "limit", "rate", "limit"]);
    expect(screen.getByRole("option", { name: "Budgets" }).parentElement).toHaveStyle({ height: "34px" });
  });

  it("shows the items as given, in their order, when it doesn't filter: the caller ranks them", () => {
    render(
      <CommandPalette
        inline
        query="kaeso"
        filter={false}
        groups={[
          {
            label: "Pages",
            items: [
              { id: "b", label: "Second" },
              { id: "a", label: "First" },
            ],
          },
        ]}
      />,
    );
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["Second", "First"]);
  });

  it("moves with the arrows, wraps around, and runs the active command with Enter", async () => {
    const onSelect = vi.fn();
    render(<CommandPalette inline groups={groups(onSelect)} />);
    const input = screen.getByRole("combobox");
    await userEvent.type(input, "{ArrowUp}");
    expect(screen.getByRole("option", { name: /Switch project/ })).toHaveAttribute("aria-selected", "true");
    await userEvent.type(input, "{ArrowDown}{ArrowDown}");
    expect(screen.getByRole("option", { name: /API keys/ })).toHaveAttribute("aria-selected", "true");
    await userEvent.type(input, "{End}");
    expect(screen.getByRole("option", { name: /Switch project/ })).toHaveAttribute("aria-selected", "true");
    await userEvent.type(input, "{Home}{Enter}");
    expect(onSelect).toHaveBeenCalledTimes(1);
  });

  it("starts again at the first result when the query or the page changes", async () => {
    render(<CommandPalette inline groups={groups()} />);
    const input = screen.getByRole("combobox");
    await userEvent.type(input, "{ArrowUp}");
    await userEvent.type(input, "s");
    expect(screen.getAllByRole("option")[0]).toHaveAttribute("aria-selected", "true");
    await userEvent.type(input, "{Backspace}{ArrowUp}{Enter}");
    expect(screen.getByRole("option", { name: "Checkout" })).toHaveAttribute("aria-selected", "true");
    await userEvent.type(input, "{Backspace}l");
    expect(screen.getAllByRole("option")[0]).toHaveAttribute("aria-selected", "true");
  });

  it("opens a nested page and goes back with Backspace on an empty query", async () => {
    render(<CommandPalette inline keyHints groups={groups()} />);
    await userEvent.click(screen.getByRole("option", { name: /Switch project/ }));
    expect(screen.getByRole("option", { name: "Checkout" })).toBeInTheDocument();
    expect(screen.getByText("Back")).toBeInTheDocument();
    await userEvent.type(screen.getByRole("combobox"), "{Backspace}");
    expect(screen.getByRole("option", { name: /Request logs/ })).toBeInTheDocument();
    expect(screen.getByRole("option", { name: /Switch project/ })).toHaveAttribute("aria-selected", "true");
  });

  it("says when nothing matches, and the arrows do nothing then", async () => {
    render(<CommandPalette inline groups={groups()} emptyText="Nothing here" defaultQuery="zzz" />);
    const input = screen.getByRole("combobox");
    await userEvent.type(input, "{ArrowDown}{ArrowUp}{Enter}");
    expect(screen.getByRole("listbox")).toHaveTextContent("Nothing here");
  });

  it("shows a loading bar for a loading group and reports the query", async () => {
    const onQueryChange = vi.fn();
    const { container } = render(<CommandPalette inline groups={[{ label: "Search", items: [], loading: true }]} onQueryChange={onQueryChange} />);
    expect(container.querySelector(".animate-indeterminate")).not.toBeNull();
    await userEvent.type(screen.getByRole("combobox"), "a");
    expect(onQueryChange).toHaveBeenLastCalledWith("a");
    expect(screen.queryByText("No results")).toBeNull();
  });

  it("shows the query it is given and reports what is typed on top of it", async () => {
    const onQueryChange = vi.fn();
    const { rerender } = render(<CommandPalette inline groups={groups()} query="req" onQueryChange={onQueryChange} />);
    const input = screen.getByRole("combobox");
    expect(input).toHaveValue("req");
    await userEvent.type(input, "u");
    expect(onQueryChange).toHaveBeenLastCalledWith("requ");
    rerender(<CommandPalette inline groups={groups()} query="keys" onQueryChange={onQueryChange} />);
    expect(input).toHaveValue("keys");
    expect(screen.getByRole("option", { name: /API keys/ })).toBeInTheDocument();
  });

  it("tells the host when entering a page clears the query, which is there again on the way back", async () => {
    const onQueryChange = vi.fn();
    render(<CommandPalette inline groups={groups()} defaultQuery="swi" onQueryChange={onQueryChange} />);
    await userEvent.click(screen.getByRole("option", { name: /Switch project/ }));
    expect(onQueryChange).toHaveBeenLastCalledWith("");
    expect(screen.getByRole("combobox")).toHaveValue("");
    await userEvent.type(screen.getByRole("combobox"), "{Backspace}");
    expect(onQueryChange).toHaveBeenLastCalledWith("swi");
    expect(screen.getByRole("combobox")).toHaveValue("swi");
  });

  it("stops at an empty field while Backspace is held down, and goes back at the next press", async () => {
    render(<CommandPalette inline groups={groups()} />);
    await userEvent.click(screen.getByRole("option", { name: /Switch project/ }));
    const input = screen.getByRole("combobox");
    fireEvent.keyDown(input, { key: "Backspace", repeat: true });
    expect(screen.getByRole("option", { name: "Checkout" })).toBeInTheDocument();
    fireEvent.keyDown(input, { key: "Backspace" });
    expect(screen.queryByRole("option", { name: "Checkout" })).toBeNull();
  });

  it("leaves Enter and the arrows to an input method that is putting a word together", () => {
    const onSelect = vi.fn();
    render(<CommandPalette inline groups={groups(onSelect)} />);
    const input = screen.getByRole("combobox");
    fireEvent.keyDown(input, { key: "ArrowDown", isComposing: true });
    fireEvent.keyDown(input, { key: "Enter", isComposing: true });
    expect(onSelect).not.toHaveBeenCalled();
    expect(screen.getAllByRole("option")[0]).toHaveAttribute("aria-selected", "true");
  });

  it("opens and closes with ⌘K and closes after running a command", async () => {
    const onSelect = vi.fn();
    const onOpenChange = vi.fn();
    render(<CommandPalette groups={groups(onSelect)} onOpenChange={onOpenChange} />);
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(await screen.findByRole("dialog", { name: "Command palette" })).toBeInTheDocument();
    await userEvent.click(screen.getByRole("option", { name: /API keys/ }));
    expect(onSelect).toHaveBeenCalled();
    expect(onOpenChange).toHaveBeenLastCalledWith(false);
    fireEvent.keyDown(window, { key: "K", ctrlKey: true });
    expect(onOpenChange).toHaveBeenLastCalledWith(true);
  });

  it("stands in the middle of the window with one height, whatever a search leaves of its rows", async () => {
    render(<CommandPalette open groups={groups()} />);
    const palette = await screen.findByRole("dialog", { name: "Command palette" });
    expect(palette.parentElement).toHaveClass("fixed", "inset-0", "flex", "items-center", "justify-center");
    expect(palette).toHaveClass("palette-room", "flex", "flex-col");
    const css = readFileSync(join(import.meta.dirname, "../../styles/kaeso.css"), "utf8");
    expect(css).toMatch(/@utility palette-room \{\s*height: min\(512px, /);
  });

  it("follows a controlled open and ignores the hotkey when it is turned off", () => {
    const onOpenChange = vi.fn();
    render(<CommandPalette open hotkey={false} groups={groups()} onOpenChange={onOpenChange} />);
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(onOpenChange).not.toHaveBeenCalled();
  });

  it("puts the group with the best hit first, and captions one that is still loading only before anything is typed", async () => {
    render(
      <CommandPalette
        inline
        groups={[
          { label: "Pages", items: [{ id: "models", label: "Models", keywords: ["alias"] }] },
          { label: "Headings", items: [{ id: "aliases", label: "Aliases" }] },
          { label: "Find", loading: true, items: [] },
        ]}
      />,
    );
    const input = screen.getByRole("combobox");
    expect(input).toHaveAttribute("data-palette-input");
    expect(screen.getByText("Find")).toBeInTheDocument();
    await userEvent.type(input, "alias");
    expect(labels()).toEqual(["Aliases", "Models"]);
    expect(screen.getAllByRole("option")[0]).toHaveAttribute("aria-selected", "true");
    expect(screen.queryByText("Find")).toBeNull();
    await userEvent.type(input, "zzz");
    expect(screen.getByRole("listbox")).toHaveTextContent("Loading…");
  });

  it("makes the hovered row active", () => {
    render(<CommandPalette inline groups={groups()} />);
    fireEvent.mouseMove(screen.getByRole("option", { name: /API keys/ }), { screenX: 40, movementX: 4 });
    expect(screen.getByRole("option", { name: /API keys/ })).toHaveAttribute("aria-selected", "true");
  });

  it("forwards its ref to the dialog when open, and to the panel when inline", () => {
    const ref = createRef<HTMLDivElement>();
    const { unmount } = render(<CommandPalette ref={ref} open groups={groups()} />);
    expect(ref.current).toBe(screen.getByRole("dialog", { name: "Command palette" }));
    unmount();
    render(<CommandPalette ref={ref} inline groups={groups()} />);
    expect(ref.current).toHaveClass("rounded-dialog");
    expect(ref.current).toContainElement(screen.getByRole("combobox"));
  });
});

describe("CommandPalette pages", () => {
  it("goes back from a nested page with its chip, with Escape on an empty query, and clears a query first", async () => {
    const onOpenChange = vi.fn();
    render(<CommandPalette open onOpenChange={onOpenChange} hotkey={false} groups={groups()} />);
    await userEvent.click(await screen.findByRole("option", { name: /Switch project/ }));
    const back = screen.getByRole("button", { name: "Switch project, go back" });
    expect(screen.getByRole("combobox")).toHaveAttribute("placeholder", "Search");
    await userEvent.click(back);
    expect(screen.getByRole("option", { name: /Request logs/ })).toBeInTheDocument();
    expect(screen.getByRole("combobox")).toHaveFocus();
    await userEvent.click(screen.getByRole("option", { name: /Switch project/ }));
    await userEvent.type(screen.getByRole("combobox"), "chec");
    await userEvent.keyboard("{Escape}");
    expect(screen.getByRole("combobox")).toHaveValue("");
    expect(screen.getByRole("option", { name: "Checkout" })).toBeInTheDocument();
    await userEvent.keyboard("{Escape}");
    expect(screen.getByRole("option", { name: /Request logs/ })).toBeInTheDocument();
    expect(onOpenChange).not.toHaveBeenCalled();
    await userEvent.keyboard("{Escape}");
    expect(onOpenChange).toHaveBeenLastCalledWith(false);
  });

  it("closes on Escape from the first page, even with a search typed", async () => {
    const onOpenChange = vi.fn();
    render(<CommandPalette open onOpenChange={onOpenChange} hotkey={false} groups={groups()} />);
    await userEvent.type(await screen.findByRole("combobox"), "logs");
    await userEvent.keyboard("{Escape}");
    expect(onOpenChange).toHaveBeenLastCalledWith(false);
  });

  it("names a result by its label first, with its hint after a pause", () => {
    render(<CommandPalette inline groups={groups()} />);
    const name = /^Request logs\s*,\s*Every call\s*,\s*G\s*L$/i;
    expect(screen.getByRole("option", { name })).toBeInTheDocument();
    // The marks part "Request" for the eye alone, and the keys the row shows are still said.
    fireEvent.change(screen.getByRole("combobox"), { target: { value: "req" } });
    const marked = screen.getByRole("option", { name });
    expect(marked.querySelector("[data-found]")).toHaveTextContent("Req");
    expect(marked).not.toHaveAttribute("aria-label");
  });

  it("keeps ⌘K from opening a second dialog over another one", () => {
    const onOpenChange = vi.fn();
    render(
      <>
        <div role="dialog" aria-label="Create key" data-open="" />
        <CommandPalette onOpenChange={onOpenChange} groups={groups()} />
      </>,
    );
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    expect(onOpenChange).not.toHaveBeenCalled();
  });

  it("captions a group that is still loading without a count, with a loading row under it", () => {
    render(<CommandPalette inline groups={[{ label: "Logs", items: [], loading: true }, ...groups()]} />);
    const caption = screen.getByText("Logs");
    expect(caption.parentElement).toHaveTextContent(/^Logs$/);
    expect(screen.getByText("Loading…")).toBeInTheDocument();
  });
});

const plain = (label: string, more: Partial<CommandItem> = {}): CommandItem => ({ id: label, label, ...more });
// What the rows show: a marked name stands there a second time, whole, for screen readers alone.
const shown = (el: Element) => {
  const copy = el.cloneNode(true) as Element;
  for (const hidden of copy.querySelectorAll(".sr-only")) hidden.remove();
  return copy.textContent;
};
const labels = () => screen.getAllByRole("option").map(shown);

describe("CommandPalette search", () => {
  const install: CommandGroup[] = [
    {
      label: "Go to",
      items: [
        plain("All pages", {
          children: [
            {
              label: "Pages",
              items: [
                plain("Request logs", { hint: "Checkout" }),
                plain("Limits", { hint: "Checkout", keywords: ["budgets"] }),
                plain("Logging", { hint: "Instance" }),
                plain("API keys", { hint: "Checkout" }),
              ],
            },
          ],
        }),
        plain("Switch project", { children: [{ items: [plain("Logistics", { action: "Switch" })] }] }),
      ],
    },
  ];

  it("finds what stands on nested pages from the first one, each under its page's caption, or its item's", async () => {
    render(<CommandPalette inline groups={install} />);
    expect(labels()).toEqual(["All pages", "Switch project"]);
    await userEvent.type(screen.getByRole("combobox"), "log");
    expect(within(screen.getByRole("group", { name: "Pages" })).getAllByRole("option")).toHaveLength(2);
    expect(within(screen.getByRole("group", { name: "Switch project" })).getByRole("option")).toHaveTextContent("Logistics");
  });

  it("finds mistyped words, other words for a thing, and first letters, and marks the letters it found", async () => {
    render(<CommandPalette inline groups={install} />);
    const input = screen.getByRole("combobox");
    for (const [typed, found] of [
      ["reqest logs", "Request logs"],
      ["budgte", "Limits"],
      ["ak", "API keys"],
    ] as const) {
      await userEvent.clear(input);
      await userEvent.type(input, typed);
      expect(labels()).toEqual([expect.stringContaining(found)]);
    }
    expect([...document.querySelectorAll("[data-found]")].map((m) => m.textContent)).toEqual(["A", "k"]);
  });

  it("shows the first hits of a long group while others have some, and the rest at a press, starting at the first new one", async () => {
    const many: CommandGroup[] = [
      { label: "Models", items: Array.from({ length: 12 }, (_, i) => plain(`gpt-${i}`)) },
      { label: "Projects", items: [plain("My gpt tests")] },
    ];
    render(<CommandPalette inline groups={many} counts />);
    await userEvent.type(screen.getByRole("combobox"), "gpt");
    expect(labels()).toEqual(["gpt-0", "gpt-1", "gpt-2", "gpt-3", "gpt-4", "7 more", "My gpt tests"]);
    expect(screen.getByText("12")).toBeInTheDocument();
    await userEvent.keyboard("{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}{ArrowDown}");
    expect(screen.getByText("Show")).toBeInTheDocument();
    await userEvent.keyboard("{Enter}");
    expect(labels()).toHaveLength(13);
    expect(screen.getByRole("option", { name: "gpt-5" })).toHaveAttribute("aria-selected", "true");
    await userEvent.type(screen.getByRole("combobox"), "-");
    expect(labels()).toHaveLength(12);
  });

  it("moves nothing that is there when more arrives for the same search", async () => {
    const page = (late: CommandItem[], loading: boolean): CommandGroup[] => [
      { label: "Keys", items: late, loading },
      { label: "Pages", items: [plain("Checkout page")] },
    ];
    const { rerender } = render(<CommandPalette inline query="check" groups={page([], true)} />);
    expect(labels()).toEqual(["Checkout page"]);
    rerender(<CommandPalette inline query="check" groups={page([plain("my check")], true)} />);
    rerender(<CommandPalette inline query="check" groups={page([plain("check"), plain("my check")], false)} />);
    expect(labels()).toEqual(["Checkout page", "my check", "check"]);
    rerender(<CommandPalette inline query="chec" groups={page([plain("check"), plain("my check")], false)} />);
    expect(labels()).toEqual(["check", "my check", "Checkout page"]);
  });

  it("keeps every row that stands there when another group arrives for the same search, and the choice among them", async () => {
    const models = Array.from({ length: 12 }, (_, i) => plain(`gpt-${i}`));
    const page = (keys: CommandItem[], loading = false): CommandGroup[] => [
      { label: "Models", items: models },
      { label: "Keys", items: keys, loading },
    ];
    const { rerender } = render(<CommandPalette inline query="gpt" groups={page([])} />);
    expect(labels()).toHaveLength(12);
    for (let i = 0; i < 8; i++) await userEvent.type(screen.getByRole("combobox"), "{ArrowDown}");
    rerender(<CommandPalette inline query="gpt" groups={page([plain("gpt key")])} />);
    expect(labels()).toHaveLength(13);
    expect(screen.getByRole("option", { name: "gpt-8" })).toHaveAttribute("aria-selected", "true");
    rerender(<CommandPalette inline query="gpt-" groups={page([], true)} />);
    expect(labels()).toHaveLength(6);
    expect(labels().at(-1)).toBe("7 more");
  });

  it("offers what only comes near once nothing more can arrive that fits as it was typed", () => {
    const page = (items: CommandItem[], loading: boolean): CommandGroup[] => [
      { label: "Pages", items: [plain("Limits")] },
      { label: "Keys", items, loading },
    ];
    const { rerender } = render(<CommandPalette inline query="limt" groups={page([], true)} />);
    expect(screen.queryAllByRole("option")).toHaveLength(0);
    rerender(<CommandPalette inline query="limt" groups={page([], false)} />);
    expect(labels()).toEqual(["Limits"]);
    rerender(<CommandPalette inline query="limt" groups={page([plain("limt-test")], false)} />);
    expect(labels()).toEqual(["limt-test"]);
  });

  it("runs the row that was chosen where two pages have an item of one id, and any id a caller gives", async () => {
    const [status, role, more] = [vi.fn(), vi.fn(), vi.fn()];
    const all = (label: string, onSelect: () => void) => plain(label, { children: [{ items: [{ id: "all", label: `All of ${label}`, onSelect }] }] });
    render(<CommandPalette inline groups={[{ items: [all("Status", status), all("Role", role), plain("Settings", { id: "~more~0", onSelect: more })] }]} />);
    await userEvent.click(screen.getByRole("option", { name: "Settings" }));
    expect(more).toHaveBeenCalledTimes(1);
    await userEvent.type(screen.getByRole("combobox"), "all of");
    await userEvent.click(screen.getByRole("option", { name: "All of Role" }));
    expect([status.mock.calls.length, role.mock.calls.length]).toEqual([0, 1]);
  });

  it("waits for a nested page that still loads before it says that nothing matches", () => {
    const page = (loading: boolean): CommandGroup[] => [{ items: [plain("Projects", { children: [{ items: [], loading }] })] }];
    const { rerender } = render(<CommandPalette inline query="qqqq" groups={page(true)} elsewhere={[plain("Search the docs")]} />);
    expect(screen.queryAllByRole("option")).toHaveLength(0);
    expect(screen.getByRole("listbox")).toHaveTextContent("Loading…");
    rerender(<CommandPalette inline query="qqqq" groups={page(false)} elsewhere={[plain("Search the docs")]} />);
    expect(labels()).toEqual(["Search the docs"]);
  });

  it("leads on from what it found, and from nothing, once everything has loaded", async () => {
    const onSelect = vi.fn();
    const elsewhere = [plain("Search the docs", { onSelect })];
    const { rerender } = render(<CommandPalette inline groups={install} elsewhere={elsewhere} />);
    expect(labels()).not.toContain("Search the docs");
    await userEvent.type(screen.getByRole("combobox"), "limits");
    expect(labels()).toEqual([expect.stringContaining("Limits"), "Search the docs"]);
    await userEvent.clear(screen.getByRole("combobox"));
    await userEvent.type(screen.getByRole("combobox"), "qqqq");
    expect(within(screen.getByRole("group", { name: "No results for “qqqq”" })).getByRole("option")).toHaveAttribute("aria-selected", "true");
    expect(await screen.findByRole("status")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("No results for “qqqq”"));
    rerender(<CommandPalette inline groups={[...install, { label: "Keys", items: [], loading: true }]} elsewhere={elsewhere} />);
    expect(screen.queryByRole("option", { name: "Search the docs" })).toBeNull();
    rerender(<CommandPalette inline groups={install} elsewhere={elsewhere} emptyText="Nothing here" />);
    expect(screen.getByRole("group", { name: "Nothing here" })).toBeInTheDocument();
    await userEvent.keyboard("{Enter}");
    expect(onSelect).toHaveBeenCalledTimes(1);
  });

  it("says at its foot what Enter does with the chosen row, and what Escape does", async () => {
    render(<CommandPalette inline groups={install} />);
    expect(screen.getByText("Show")).toBeInTheDocument();
    expect(screen.getByText("Close")).toBeInTheDocument();
    await userEvent.keyboard("{ArrowDown}{Enter}");
    expect(screen.getByText("Switch")).toBeInTheDocument();
    await userEvent.type(screen.getByRole("combobox"), "zz");
    expect(screen.queryByText("Switch")).toBeNull();
    expect(screen.getByText("Clear")).toBeInTheDocument();
  });

  it("leaves the foot out when asked", () => {
    render(<CommandPalette inline keyHints={false} groups={install} />);
    expect(screen.queryByText("Close")).toBeNull();
  });

  it("shows a page's groups as they are now, also when they arrive after it was opened, and nothing once it is gone", async () => {
    const page = (loaded: boolean): CommandGroup[] => [
      { items: [plain("Projects", { children: [{ items: loaded ? [plain("Checkout")] : [], loading: !loaded }] }), plain("Other", { children: [] })] },
    ];
    const { rerender } = render(<CommandPalette inline groups={page(false)} />);
    await userEvent.keyboard("{Enter}");
    expect(screen.queryAllByRole("option")).toHaveLength(0);
    rerender(<CommandPalette inline groups={page(true)} />);
    expect(labels()).toEqual(["Checkout"]);
    rerender(<CommandPalette inline groups={[]} />);
    expect(screen.queryAllByRole("option")).toHaveLength(0);
  });

  it("draws an item's own mark in place of an icon", () => {
    render(<CommandPalette inline groups={[{ items: [plain("GPT-5", { leading: <i data-testid="mark" />, icon: icons.model })] }]} />);
    expect(screen.getByTestId("mark")).toBeInTheDocument();
    expect(screen.getByRole("option").querySelector("svg")).toBeNull();
  });

  it("leaves the chosen row alone while the rows move under a mouse that rests", () => {
    render(<CommandPalette inline groups={install} />);
    const [first, second] = screen.getAllByRole("option");
    fireEvent.mouseMove(second!, { screenX: 40, screenY: 40 });
    expect(first).toHaveAttribute("aria-selected", "true");
    fireEvent.mouseMove(second!, { screenX: 40, screenY: 44 });
    expect(second).toHaveAttribute("aria-selected", "true");
    fireEvent.mouseMove(first!, { screenX: 40, screenY: 44 });
    expect(second).toHaveAttribute("aria-selected", "true");
  });

  it("gives a search with a look of its own the same results", () => {
    expect(findCommands(install, " lgos ").map((g) => [g.label, g.items.map((i) => i.label)])).toEqual([["Pages", ["Request logs"]]]);
    expect(findCommands(install, "")).toHaveLength(1);
  });

  it("finds small and capital letters, accents, ß, joined words and Chinese the way people type them", () => {
    const names = ["Schlüssel für Straße", "GPT-5 mini", "请求日志", "Émile Zola", "checkout", "강민서", "김민수"].map((n) => plain(n));
    const found = (query: string) => findCommands([{ items: names }], query).flatMap((g) => g.items.map((i) => i.label));
    expect(found("SCHLUSSEL fur")).toEqual(["Schlüssel für Straße"]);
    expect(found("gpt5")).toEqual(["GPT-5 mini"]);
    expect(found("pt5")).toEqual([]);
    expect(found("日志")).toEqual(["请求日志"]);
    expect(found("emile")).toEqual(["Émile Zola"]);
    expect(found("김민수")).toEqual(["김민수"]);
    expect(found("kout")).toEqual(["checkout"]);
    // One letter of four may be wrong, two of eight, and none of three.
    expect(found("chekout")).toEqual(["checkout"]);
    expect(found("cehckuot")).toEqual(["checkout"]);
    expect(found("gtp")).toEqual([]);
    expect(found("x".repeat(80))).toEqual([]);
  });

  it("finds another word for a thing by how it begins, not by a few letters somewhere in it", () => {
    const items = [plain("Models", { keywords: ["catalogue"] }), plain("checkout", { hint: "sk-1mYtY7" })];
    const found = (query: string) => findCommands([{ items }], query).flatMap((g) => g.items.map((i) => i.label));
    expect(found("log")).toEqual([]);
    expect(found("cata")).toEqual(["Models"]);
    expect(["alo", "alog"].map(found)).toEqual([[], ["Models"]]);
    expect(found("mYtY")).toEqual(["checkout"]);
  });

  it("puts what is named exactly so first, then what begins with it, then the order it was given in", () => {
    const items = ["my logs", "log out", "logs", "Request logs", "catalogs"].map((n) => plain(n));
    expect(findCommands([{ items }], "logs")[0]?.items.map((i) => i.label)).toEqual(["logs", "my logs", "Request logs", "catalogs"]);
  });

  it("marks words that lie over each other, and joined ones, as one", () => {
    render(<CommandPalette inline defaultQuery="req request gpt5" groups={[{ items: [plain("Requests to GPT-5")] }]} />);
    expect([...document.querySelectorAll("[data-found]")].map((m) => m.textContent)).toEqual(["Request", "GPT-5"]);
  });
});

describe("CommandPalettePending", () => {
  it("stands where the palette will, says that it loads and shows what is typed meanwhile", () => {
    const ref = createRef<HTMLDivElement>();
    render(<CommandPalettePending ref={ref} query="log" />);
    const pending = screen.getByRole("dialog", { name: "Command palette" });
    expect(ref.current).toBe(pending);
    expect(pending).toHaveAttribute("aria-busy", "true");
    expect(pending).toHaveClass("palette-room", "w-640");
    expect(pending).toHaveTextContent("log");
  });
});
