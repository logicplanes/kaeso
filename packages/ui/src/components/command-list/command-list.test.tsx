import { createRef, useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { CommandList, type CommandListGroup, type CommandListItem } from "./command-list.js";
import { PickerPopover, PickerTrigger } from "./picker-popover.js";
import { commandMatch, itemMatch } from "./match.js";
import { Dialog } from "../dialog/dialog.js";
import { renderToString } from "react-dom/server";
import { phone, screenOf } from "../../../test/phone.js";

const groups: CommandListGroup[] = [
  {
    id: "openai",
    label: "OpenAI",
    count: 3,
    items: [
      { value: "gpt-5", label: "GPT-5", keywords: ["gpt-5", "OpenAI"] },
      { value: "gpt-5-mini", label: "GPT-5 mini", keywords: ["gpt-5-mini", "OpenAI"] },
      { value: "gpt-4.1", label: "GPT-4.1", keywords: ["gpt-4.1", "OpenAI"], disabled: true },
    ],
  },
  {
    id: "anthropic",
    label: "Anthropic",
    count: 1,
    items: [{ value: "claude-sonnet-4-5", label: "Claude Sonnet 4.5", keywords: ["claude-sonnet-4-5", "Anthropic"], meta: "200K" }],
  },
];

const many = (count: number): CommandListGroup[] =>
  Array.from({ length: 10 }, (_, g) => ({
    id: `p${g}`,
    label: `Provider ${g}`,
    items: Array.from({ length: count / 10 }, (_, i) => ({ value: `p${g}-m${i}`, label: `Model ${g}-${i}` })),
  }));

function Harness({ onSelect = () => {}, multiple = false }: { onSelect?: (v: string) => void; multiple?: boolean }) {
  const [value, setValue] = useState<string[]>([]);
  return (
    <CommandList
      groups={groups}
      aria-label="Models"
      multiple={multiple}
      value={value}
      autoFocus
      onSelect={(v) => {
        onSelect(v);
        setValue((cur) => (multiple ? (cur.includes(v) ? cur.filter((x) => x !== v) : [...cur, v]) : [v]));
      }}
    />
  );
}

const active = () => {
  const id = screen.getByRole("combobox").getAttribute("aria-activedescendant");
  return id ? document.getElementById(id) : null;
};

describe("commandMatch", () => {
  it("ranks exact, prefix, word and loose matches, and needs every word", () => {
    expect(commandMatch("gpt-5", ["gpt-5"])).toBeGreaterThan(commandMatch("gpt", ["gpt-5"]));
    expect(commandMatch("mini", ["GPT-5 mini"])).toBeGreaterThan(commandMatch("ini", ["GPT-5 mini"]));
    expect(commandMatch("gpt5mini", ["gpt-5-mini"])).toBeGreaterThan(0);
    expect(commandMatch("snt", ["claude-sonnet"])).toBeGreaterThan(0);
    expect(commandMatch("sonnet anthropic", ["Claude Sonnet 4.5", "Anthropic"])).toBeGreaterThan(0);
    expect(commandMatch("sonnet openai", ["Claude Sonnet 4.5", "Anthropic"])).toBe(0);
    expect(commandMatch("zq", ["gpt-5"])).toBe(0);
    expect(commandMatch("  ", ["gpt-5"])).toBe(1);
  });

  it("scores an item as its label and keywords, and again when the query changes", () => {
    const item = { value: "gpt-5-mini", label: "GPT-5 mini", keywords: ["gpt-5-mini", "OpenAI"] };
    for (const q of ["mini", "openai", "gpt5mini", "mni", "zq", "", "mini"]) {
      expect(itemMatch(item, q)).toBe(commandMatch(q, [item.label, ...item.keywords]));
    }
  });

  it("scores items as they are typed letter by letter, also once earlier letters matched none", () => {
    const items = [
      { value: "a", label: "Claude Sonnet 4.5", keywords: ["claude-sonnet-4-5", "Anthropic", "anthropic"] },
      { value: "b", label: "GPT-5 mini", keywords: ["gpt-5-mini", "OpenAI", "openai"] },
      { value: "c", label: "Gemini 2.5 Pro", keywords: ["gemini-2.5-pro", "Google", "google"] },
      { value: "d", label: "o3", keywords: ["o3", "OpenAI", "openai"] },
    ];
    for (const typed of ["claude sonnet", "gpt-5-mini", "gp5mini", "snt", "o3 openai", "gemini pro x", "--x"]) {
      for (let i = 1; i <= typed.length; i++) {
        const q = typed.slice(0, i).trim();
        for (const item of items) expect(itemMatch(item, q)).toBe(commandMatch(q, [item.label, ...item.keywords]));
      }
    }
  });
});

describe("CommandList", () => {
  it("lists groups under captions with counts and names each option by its group", () => {
    render(<Harness />);
    const list = screen.getByRole("listbox", { name: "Models" });
    expect(
      within(list)
        .getAllByRole("option")
        .map((o) => o.textContent),
    ).toEqual(["GPT-5", "GPT-5 mini", "GPT-4.1", "Claude Sonnet 4.5200K"]);
    expect(list).toHaveTextContent("OpenAI3");
    expect(within(screen.getByRole("group", { name: "Anthropic" })).getByRole("option")).toHaveTextContent("Claude Sonnet 4.5");
    expect(screen.getByRole("option", { name: "GPT-4.1" })).toHaveAttribute("aria-disabled", "true");
    expect(screen.getByRole("combobox", { name: "Search" })).toHaveFocus();
  });

  it("leaves the group counts out when asked, with or without a query", async () => {
    const user = userEvent.setup();
    render(<CommandList groups={groups} aria-label="Models" counts={false} autoFocus />);
    const list = screen.getByRole("listbox", { name: "Models" });
    expect(list).not.toHaveTextContent("OpenAI3");
    await user.type(screen.getByRole("combobox"), "gpt");
    expect(list).toHaveTextContent("OpenAI");
    expect(list).not.toHaveTextContent(/OpenAI\d/);
  });

  it("moves with the arrow, Home and End keys, skips disabled rows and chooses with Enter", async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    render(<Harness onSelect={onSelect} />);
    expect(active()).toHaveTextContent("GPT-5");
    await user.keyboard("{ArrowDown}{ArrowDown}");
    expect(active()).toHaveTextContent("Claude Sonnet 4.5");
    await user.keyboard("{ArrowDown}");
    expect(active()).toHaveTextContent("GPT-5");
    await user.keyboard("{ArrowUp}");
    expect(active()).toHaveTextContent("Claude Sonnet 4.5");
    await user.keyboard("{Home}");
    expect(active()).toHaveTextContent("GPT-5");
    await user.keyboard("{End}{PageUp}{PageDown}{Enter}");
    expect(onSelect).toHaveBeenCalledWith("claude-sonnet-4-5");
    expect(screen.getByRole("option", { name: /Claude Sonnet/ })).toHaveAttribute("aria-selected", "true");
  });

  it("filters fuzzily, puts the best group first and says when nothing matches", async () => {
    const user = userEvent.setup();
    render(<Harness />);
    await user.type(screen.getByRole("combobox"), "gpt-5");
    expect(screen.getByRole("group", { name: "OpenAI" })).toHaveTextContent(/^OpenAI2GPT/);
    await user.clear(screen.getByRole("combobox"));
    await user.type(screen.getByRole("combobox"), "sonnet");
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["Claude Sonnet 4.5200K"]);
    expect(active()).toHaveTextContent("Claude Sonnet 4.5");
    await user.clear(screen.getByRole("combobox"));
    await user.type(screen.getByRole("combobox"), "mini");
    expect(screen.getAllByRole("option")[0]).toHaveTextContent("GPT-5 mini");
    await user.type(screen.getByRole("combobox"), "zzz");
    expect(screen.getByRole("listbox", { name: "Models" })).toHaveTextContent("No results for “minizzz”");
    expect(screen.queryByRole("option")).not.toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.getByRole("combobox")).toHaveValue("");
    expect(screen.getAllByRole("option")).toHaveLength(4);
  });

  it("chooses the best match when Enter follows the typing at once", async () => {
    const onSelect = vi.fn();
    render(<CommandList groups={many(5000)} aria-label="Models" autoFocus onSelect={onSelect} />);
    const search = screen.getByRole("combobox");
    fireEvent.change(search, { target: { value: "Model 7-42" } });
    fireEvent.keyDown(search, { key: "Enter" });
    expect(onSelect).toHaveBeenCalledWith("p7-m42");
  });

  it("chooses the row a click lands on when keywords arriving while searching add matches above it", () => {
    const onSelect = vi.fn();
    const contains = (item: CommandListItem, q: string) => ([item.label, ...(item.keywords ?? [])].join(" ").toLowerCase().includes(q.toLowerCase()) ? 1 : 0);
    const components = (keywords: string[]): CommandListGroup[] => [
      {
        id: "components",
        label: "Components",
        items: [
          { value: "button", label: "Button", keywords },
          { value: "select", label: "Select" },
        ],
      },
    ];
    const list = (keywords: string[]) => <CommandList groups={components(keywords)} aria-label="Pages" query="select" match={contains} onSelect={onSelect} />;
    const { rerender } = render(list([]));
    const select = screen.getByRole("option", { name: "Select" });
    rerender(list(["selector"]));
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual(["Button", "Select"]);
    expect(select).toHaveTextContent(/^Select$/);
    fireEvent.click(select);
    expect(onSelect).toHaveBeenCalledExactlyOnceWith("select");
  });

  it("leaves the highlight on the option it was moved to when more results arrive, and starts again for another search", () => {
    const onSelect = vi.fn();
    const list = (values: string[], query: string) => (
      <CommandList
        groups={[{ id: "found", items: values.map((v) => ({ value: v, label: v })) }]}
        aria-label="Found"
        query={query}
        match={() => 1}
        onSelect={onSelect}
      />
    );
    const { rerender } = render(list(["north", "northern"], "no"));
    const highlighted = () => document.getElementById(screen.getByRole("combobox").getAttribute("aria-activedescendant") ?? "")?.textContent;
    rerender(list(["best", "north", "northern"], "no"));
    expect(highlighted()).toBe("best");
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "ArrowDown" });
    rerender(list(["best", "another", "north", "northern"], "no"));
    expect(highlighted()).toBe("north");
    rerender(list(["best", "another", "northern"], "no"));
    expect(highlighted()).toBe("best");
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "ArrowDown" });
    rerender(list(["best", "another", "northern", "north"], "nor"));
    expect(highlighted()).toBe("best");
  });

  it("brings the highlighted option back into sight when more results push it down, unless the pointer chose it", () => {
    const seen: string[] = [];
    const scroll = vi.fn(function (this: HTMLElement) {
      seen.push(this.textContent);
    });
    const original = HTMLElement.prototype.scrollIntoView;
    HTMLElement.prototype.scrollIntoView = scroll;
    const list = (values: string[]) => (
      <CommandList groups={[{ id: "found", items: values.map((v) => ({ value: v, label: v })) }]} aria-label="Found" query="n " match={() => 1} />
    );
    const { rerender } = render(list(["best", "north"]));
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "ArrowDown" });
    seen.length = 0;
    rerender(list(["best", "a", "b", "c", "north"]));
    expect(seen).toEqual(["north"]);
    fireEvent.mouseMove(screen.getByRole("option", { name: "c" }), { movementX: 4 });
    rerender(list(["best", "a", "b", "more", "c", "north"]));
    expect(seen).toEqual(["north"]);
    HTMLElement.prototype.scrollIntoView = original;
  });

  it("opens at the chosen option by scrolling itself, never the page it stands in", () => {
    const scroll = vi.fn();
    const original = HTMLElement.prototype.scrollIntoView;
    HTMLElement.prototype.scrollIntoView = scroll;
    const items = Array.from({ length: 30 }, (_, i) => ({ value: `m${i}`, label: `Model ${i}` }));
    render(<CommandList groups={[{ id: "all", items }]} aria-label="Models" height="inline" value="m20" />);
    expect(screen.getByRole("listbox").scrollTop).toBeGreaterThan(600);
    expect(scroll).not.toHaveBeenCalled();
    HTMLElement.prototype.scrollIntoView = original;
  });

  it("keeps the highlight on the same one of two options with one value", () => {
    const list = (first: string[]) => (
      <CommandList
        groups={[{ id: "found", items: [...first, "twin", "twin"].map((v) => ({ value: v, label: v })) }]}
        aria-label="Found"
        query="t"
        match={() => 1}
      />
    );
    const { rerender } = render(list(["best"]));
    const at = () => screen.getAllByRole("option").findIndex((o) => o.id === screen.getByRole("combobox").getAttribute("aria-activedescendant"));
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "ArrowDown" });
    fireEvent.keyDown(screen.getByRole("combobox"), { key: "ArrowDown" });
    expect(at()).toBe(2);
    rerender(list(["best", "new"]));
    expect(at()).toBe(3);
  });

  it("keeps one row for each option when two options share a value, also when a search hides the first", () => {
    const twice: CommandListGroup[] = [
      {
        id: "recent",
        items: [
          { value: "gpt-5", label: "GPT-5" },
          { value: "gpt-5", label: "GPT-5 again" },
        ],
      },
    ];
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const { rerender } = render(<CommandList groups={twice} aria-label="Models" query="" />);
    const again = screen.getByRole("option", { name: "GPT-5 again" });
    rerender(<CommandList groups={twice} aria-label="Models" query="again" />);
    const errors = error.mock.calls.length;
    error.mockRestore();
    expect(screen.getAllByRole("option")).toEqual([again]);
    expect(again).toHaveTextContent(/^GPT-5 again$/);
    expect(errors).toBe(0);
  });

  it("toggles several rows with checkboxes", async () => {
    const user = userEvent.setup();
    render(<Harness multiple />);
    expect(screen.getByRole("listbox")).toHaveAttribute("aria-multiselectable", "true");
    await user.click(screen.getByRole("option", { name: "GPT-5" }));
    await user.click(screen.getByRole("option", { name: "GPT-5 mini" }));
    await user.click(screen.getByRole("option", { name: "GPT-4.1" }));
    expect(screen.getAllByRole("option", { selected: true }).map((o) => o.textContent)).toEqual(["GPT-5", "GPT-5 mini"]);
    await user.click(screen.getByRole("option", { name: "GPT-5" }));
    expect(screen.getAllByRole("option", { selected: true }).map((o) => o.textContent)).toEqual(["GPT-5 mini"]);
  });

  it("renders only the rows in view for thousands of models and keeps the active one", async () => {
    const user = userEvent.setup();
    render(<CommandList groups={many(5000)} aria-label="Models" autoFocus />);
    const rendered = screen.getAllByRole("option");
    expect(rendered.length).toBeLessThan(60);
    expect(rendered[0]).toHaveAttribute("aria-setsize", "5000");
    await user.keyboard("{End}");
    expect(active()).toHaveTextContent("Model 9-499");
    expect(active()).toHaveAttribute("aria-posinset", "5000");
    expect(screen.getAllByRole("option").length).toBeLessThan(80);
  });

  it("draws only the rows in view once there are more than a popover shows, and a check mark only on the chosen one", async () => {
    const user = userEvent.setup();
    render(<CommandList groups={many(120)} aria-label="Models" value="p9-m11" onSelect={() => {}} autoFocus />);
    const rendered = screen.getAllByRole("option");
    expect(rendered.length).toBeLessThan(60);
    expect(rendered[0]).toHaveAttribute("aria-setsize", "120");
    expect(active()).toHaveTextContent("Model 9-11");
    expect(within(screen.getByRole("group", { name: "Provider 9" })).getByRole("option", { name: "Model 9-11" })).toHaveAttribute("aria-selected", "true");
    expect(rendered.filter((o) => o.querySelector("svg"))).toEqual([screen.getByRole("option", { name: "Model 9-11" })]);
    await user.keyboard("{Home}");
    expect(active()).toHaveTextContent("Model 0-0");
    expect(within(screen.getByRole("group", { name: "Provider 0" })).getByRole("option", { name: "Model 0-0" })).toBe(active());
    await user.keyboard("{ArrowUp}");
    expect(active()).toHaveTextContent("Model 9-11");
  });

  it("starts on the chosen row and calls onEscape once the search is empty", async () => {
    const user = userEvent.setup();
    const onEscape = vi.fn();
    render(<CommandList groups={groups} aria-label="Models" value="claude-sonnet-4-5" onEscape={onEscape} placeholder="Search models" autoFocus />);
    expect(active()).toHaveTextContent("Claude Sonnet 4.5");
    expect(screen.getByRole("combobox", { name: "Search models" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(onEscape).toHaveBeenCalledTimes(1);
  });

  it("ends a search placeholder too long for a phone in an ellipsis", () => {
    render(<CommandList groups={groups} aria-label="Models" placeholder="Search pages, actions, keys, models and members" />);
    expect(screen.getByRole("combobox", { name: "Search pages, actions, keys, models and members" })).toHaveClass("text-ellipsis");
  });
});

describe("PickerPopover", () => {
  it("opens a searchable list from its trigger and closes after a choice", async () => {
    const user = userEvent.setup();
    function Picker() {
      const [open, setOpen] = useState(false);
      const [value, setValue] = useState<string | null>(null);
      return (
        <PickerPopover
          title="Model"
          open={open}
          onOpenChange={setOpen}
          trigger={
            <PickerTrigger aria-label="Model" placeholder="Choose a model">
              {value ?? undefined}
            </PickerTrigger>
          }
        >
          <CommandList
            groups={groups}
            aria-label="Models"
            value={value}
            autoFocus
            onSelect={(v) => {
              setValue(v);
              setOpen(false);
            }}
          />
        </PickerPopover>
      );
    }
    render(<Picker />);
    const trigger = screen.getByRole("button", { description: "Model" });
    expect(trigger).toHaveAccessibleName("Choose a model");
    await user.click(trigger);
    expect(await screen.findByRole("listbox", { name: "Models" })).toBeInTheDocument();
    await user.keyboard("mini{Enter}");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    expect(trigger).toHaveAccessibleName("gpt-5-mini");
    expect(trigger).not.toHaveAttribute("aria-label");
  });

  it("clears the search with Escape inside a dialog, then closes only the picker and returns focus", async () => {
    const user = userEvent.setup();
    const onDialog = vi.fn();
    render(
      <Dialog open onOpenChange={onDialog} title="Add models">
        <PickerPopover title="Provider" trigger={<PickerTrigger aria-label="Provider" placeholder="Choose a provider" />}>
          <CommandList groups={groups} aria-label="Providers" autoFocus />
        </PickerPopover>
      </Dialog>,
    );
    const trigger = screen.getByRole("button", { description: "Provider" });
    await user.click(trigger);
    const search = await screen.findByRole("combobox", { name: "Search" });
    await user.type(search, "gpt");
    await user.keyboard("{Escape}");
    expect(search).toHaveValue("");
    expect(screen.getByRole("listbox", { name: "Providers" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("listbox", { name: "Providers" })).not.toBeInTheDocument());
    expect(screen.getByRole("dialog", { name: "Add models" })).toBeInTheDocument();
    expect(onDialog).not.toHaveBeenCalled();
    await waitFor(() => expect(trigger).toHaveFocus());
  });

  it("is the field a dialog step focuses first", async () => {
    render(
      <Dialog open title="Create key">
        <PickerPopover title="Models" trigger={<PickerTrigger aria-label="Models" placeholder="All models" />}>
          <CommandList groups={groups} aria-label="Models" />
        </PickerPopover>
      </Dialog>,
    );
    await waitFor(() => expect(screen.getByRole("button", { description: "Models" })).toHaveFocus());
  });

  it("opens as a full-screen sheet with a title on phones", async () => {
    const user = userEvent.setup();
    phone();
    render(
      <PickerPopover title="Provider" trigger={<PickerTrigger aria-label="Provider" placeholder="Choose a provider" />}>
        <CommandList groups={groups} aria-label="Providers" />
      </PickerPopover>,
    );
    await user.click(screen.getByRole("button", { description: "Provider" }));
    const sheet = await screen.findByRole("dialog", { name: "Provider" });
    expect(within(sheet).getByRole("listbox", { name: "Providers" })).toBeInTheDocument();
    await user.click(within(sheet).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    vi.restoreAllMocks();
  });

  it("stays beside its button in a small window with a mouse, no wider than the window", async () => {
    const user = userEvent.setup();
    screenOf({ width: 480 });
    render(
      <PickerPopover title="Provider" trigger={<PickerTrigger aria-label="Provider" placeholder="Choose a provider" />}>
        <CommandList groups={groups} aria-label="Providers" />
      </PickerPopover>,
    );
    await user.click(screen.getByRole("button", { description: "Provider" }));
    const popover = await screen.findByRole("dialog", { name: "Provider" });
    expect(popover).toHaveClass("max-w-(--available-width)");
    expect(popover).not.toHaveAttribute("data-phone-layer");
    expect(within(popover).queryByRole("button", { name: "Close" })).toBeNull();
    vi.restoreAllMocks();
  });
});

describe("CommandList outside a browser", () => {
  it("renders on the server and without matchMedia", () => {
    const html = renderToString(
      <PickerPopover title="Model" trigger={<PickerTrigger aria-label="Model" placeholder="Choose a model" />}>
        <CommandList groups={groups} aria-label="Models" />
      </PickerPopover>,
    );
    expect(html).toContain("Choose a model");
    expect(renderToString(<CommandList groups={groups} aria-label="Models" />)).toContain("GPT-5");
    const original = window.matchMedia;
    Object.defineProperty(window, "matchMedia", { value: undefined, configurable: true });
    try {
      render(<CommandList groups={groups} aria-label="Models" />);
      expect(screen.getAllByRole("option")).toHaveLength(4);
      render(
        <PickerPopover title="Model" trigger={<PickerTrigger aria-label="Model" />}>
          {null}
        </PickerPopover>,
      );
      expect(screen.getByRole("button", { name: "Model" })).not.toHaveAttribute("aria-describedby");
    } finally {
      Object.defineProperty(window, "matchMedia", { value: original, configurable: true });
    }
  });
});

describe("CommandList rows", () => {
  it("keep the same 6px edge below the last row as above the first", () => {
    render(<CommandList aria-label="Models" groups={groups} value={null} onSelect={() => {}} />);
    const rows = screen.getByRole("listbox", { name: "Models" }).querySelector<HTMLElement>(":scope > [role=presentation]");
    expect(rows?.style.height).toBe(`${2 * 6 + 2 * 28 + 8 + 4 * 34}px`);
  });
});

describe("CommandList inline in a dialog step", () => {
  it("is as tall as its rows, with no room left below the last one, and keeps that height while searching", async () => {
    const { container } = render(<CommandList aria-label="Models" groups={groups} value={null} onSelect={() => {}} height="inline" />);
    const frame = container.firstElementChild as HTMLElement;
    expect(frame.style.height).toBe(`${44 + 2 * 6 + 2 * 28 + 8 + 4 * 34}px`);
    await userEvent.type(screen.getByRole("combobox"), "claude");
    expect(frame.style.height).toBe(`${44 + 2 * 6 + 2 * 28 + 8 + 4 * 34}px`);
  });

  it("leaves no room for a labelled group with no rows", () => {
    const withEmpty = [...groups, { id: "mistral", label: "Mistral", items: [] }];
    const { container } = render(<CommandList aria-label="Models" groups={withEmpty} value={null} onSelect={() => {}} height="inline" />);
    expect((container.firstElementChild as HTMLElement).style.height).toBe(`${44 + 2 * 6 + 2 * 28 + 8 + 4 * 34}px`);
  });

  it("stops at 360px and scrolls when the rows are taller", () => {
    const { container } = render(<CommandList aria-label="Models" groups={many(40)} value={null} onSelect={() => {}} height="inline" />);
    expect(container.firstElementChild).toHaveClass("max-h-360");
  });

  it("ends a group's count on the same edge as its options' meta, before the check's column once something is chosen", async () => {
    render(<Harness />);
    expect(screen.getByRole("option", { name: /Claude Sonnet 4.5/ }).lastElementChild).toHaveTextContent("200K");
    await userEvent.click(screen.getByRole("option", { name: /Claude Sonnet 4.5/ }));
    const header = screen.getByText("Anthropic", { selector: "span" }).parentElement!;
    const option = screen.getByRole("option", { name: /Claude Sonnet 4.5/ });
    expect(header).toHaveClass("gap-10");
    expect(option).toHaveClass("gap-10");
    for (const [row, text] of [
      [header, "1"],
      [option, "200K"],
    ] as const) {
      expect(row.lastElementChild).toHaveClass("size-16", "shrink-0");
      expect(row.lastElementChild!.previousElementSibling).toHaveTextContent(text);
    }
  });

  it("ends a group's count at the row's end when there is no check column", () => {
    render(<CommandList aria-label="Commands" groups={groups} onSelect={() => {}} />);
    expect(screen.getByText("Anthropic", { selector: "span" }).parentElement!.lastElementChild).toHaveTextContent("1");
  });

  it("draws a picker's trigger like a text input", () => {
    render(<PickerTrigger aria-label="Model" placeholder="Choose a model" />);
    expect(screen.getByRole("button", { name: /Choose a model/ })).toHaveClass("material-selector");
  });
});

describe("PickerPopover's ref", () => {
  it("reaches the open popover", async () => {
    const ref = createRef<HTMLDivElement>();
    render(
      <PickerPopover ref={ref} title="Provider" open trigger={<PickerTrigger aria-label="Provider" placeholder="Choose a provider" />}>
        <CommandList groups={groups} aria-label="Providers" />
      </PickerPopover>,
    );
    const popover = await screen.findByRole("dialog", { name: "Provider" });
    expect(ref.current).toBe(popover);
    expect(popover).toContainElement(screen.getByRole("listbox", { name: "Providers" }));
  });
});

describe("CommandList announcements", () => {
  it("tells a screen reader how many rows match once typing pauses, and when none do", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      render(<CommandList aria-label="Models" groups={groups} value={null} onSelect={() => {}} />);
      const status = screen.getByRole("status");
      expect(status).toBeEmptyDOMElement();
      fireEvent.change(screen.getByRole("combobox"), { target: { value: "claude" } });
      expect(status).toBeEmptyDOMElement();
      await act(() => vi.advanceTimersByTimeAsync(500));
      expect(status).toHaveTextContent(/^\d+ results?$/);
      fireEvent.change(screen.getByRole("combobox"), { target: { value: "zzz" } });
      await act(() => vi.advanceTimersByTimeAsync(500));
      expect(status).toHaveTextContent("No results for “zzz”");
      expect(screen.getByRole("listbox", { name: "Models" })).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("CommandList's lines", () => {
  it("rules the search off from the rows with a full hairline, its icon on the rows' 18px line in the palette size", () => {
    render(<CommandList groups={groups} aria-label="Models" size="lg" height="fill" />);
    const search = screen.getByRole("combobox").parentElement!;
    expect(search).toHaveClass("hairline-b-strong", "px-18");
  });
});

describe("CommandList figures", () => {
  it("sets an item's note naming a model as written, and a size in tabular figures", () => {
    render(
      <CommandList
        aria-label="Models"
        groups={[
          {
            id: "g",
            label: "Models",
            items: [
              { value: "a", label: "Smart", meta: "gpt-5-mini" },
              { value: "b", label: "Long", meta: "200K" },
            ],
          },
        ]}
      />,
    );
    expect(screen.getByText("gpt-5-mini")).not.toHaveClass("tabular");
    expect(screen.getByText("200K")).toHaveClass("tabular");
  });
});

describe("PickerPopover", () => {
  it("stays open when a turned tablet makes a sheet of it, and a popover again", async () => {
    const setViewport = (width: number) =>
      (window as unknown as { happyDOM: { setViewport: (v: { width: number; height: number }) => void } }).happyDOM.setViewport({ width, height: 800 });
    setViewport(1024);
    render(
      <PickerPopover title="Choose a model" trigger={<button type="button">Model</button>}>
        <CommandList groups={groups} aria-label="Models" />
      </PickerPopover>,
    );
    fireEvent.click(screen.getByRole("button", { name: "Model" }));
    expect(await screen.findByRole("listbox", { name: "Models" })).toBeInTheDocument();
    for (const width of [744, 1024]) {
      act(() => setViewport(width));
      expect(await screen.findByRole("dialog", { name: "Choose a model" })).toBeInTheDocument();
      expect(screen.getByRole("listbox", { name: "Models" })).toBeInTheDocument();
    }
    fireEvent.click(screen.getByRole("button", { name: "Model", hidden: true }));
    await waitFor(() => expect(screen.queryByRole("listbox", { name: "Models" })).toBeNull());
  });
});
