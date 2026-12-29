import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ProviderPicker, type ProviderPickerOption, type ProviderPickerProps } from "./provider-picker.js";
import { LocaleProvider } from "../../i18n/index.js";

const providers: ProviderPickerOption[] = [
  { id: "openai", name: "OpenAI", connected: true, hint: "2 keys" },
  { id: "togetherai", name: "Together AI" },
  { id: "anthropic", name: "Anthropic", connected: true, hint: "1 key" },
  { id: "groq", name: "Groq" },
  { id: "deepseek", name: "DeepSeek", disabled: true },
];

const many: ProviderPickerOption[] = [
  ...providers,
  { id: "mistral", name: "Mistral" },
  { id: "minimax", name: "MiniMax" },
  { id: "gemini-agent-platform", name: "Gemini Enterprise Agent Platform" },
  { id: "amazon-bedrock", name: "Amazon Bedrock" },
  { id: "xai", name: "SpaceX" },
];

const shown = (o: HTMLElement) =>
  [...o.children]
    .filter((c) => !c.hasAttribute("aria-hidden"))
    .map((c) => c.textContent)
    .join("");
const names = (el: HTMLElement) => within(el).getAllByRole("option").map(shown);

describe("ProviderPicker", () => {
  it("lists connected providers first with their hints, then the rest from A to Z", async () => {
    render(<ProviderPicker providers={providers} aria-label="Provider" />);
    expect(names(await screen.findByRole("group", { name: "Connected" }))).toEqual(["Anthropic1 key", "OpenAI2 keys"]);
    expect(names(screen.getByRole("group", { name: "Other providers" }))).toEqual(["DeepSeek", "Groq", "Together AI"]);
    expect(screen.getByRole("option", { name: "DeepSeek" })).toHaveAttribute("aria-disabled", "true");
  });

  it("draws the provider icon where a provider has no mark, and names one without a name by its id", async () => {
    render(<ProviderPicker providers={[{ id: "acme", name: "Zenith Labs" }, { id: "gemini" }]} aria-label="Provider" />);
    const zenith = await screen.findByRole("option", { name: "Zenith Labs" });
    expect(zenith.querySelector("[aria-hidden]")).toHaveTextContent(/^$/);
    expect(zenith.querySelector("[aria-hidden] svg")).not.toBeNull();
    expect(screen.getByRole("option", { name: "gemini" })).toBeInTheDocument();
  });

  it("skips the captions when nothing is connected and says when no provider matches", async () => {
    const user = userEvent.setup();
    render(<ProviderPicker providers={providers.map((p) => ({ ...p, connected: false }))} aria-label="Provider" autoFocus />);
    expect(names(await screen.findByRole("listbox", { name: "Provider" }))[0]).toBe("Anthropic1 key");
    expect(screen.queryByRole("group")).not.toBeInTheDocument();
    await user.keyboard("tgt");
    expect(names(screen.getByRole("listbox"))[0]).toBe("Together AI");
    await user.keyboard("zz");
    expect(screen.getByRole("listbox", { name: "Provider" })).toHaveTextContent("No providers match");
  });

  it("chooses with the keyboard in a dialog step", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn();
    function Step() {
      const [value, setValue] = useState<string | null>("openai");
      return (
        <ProviderPicker
          providers={providers}
          label="Provider"
          value={value}
          onValueChange={(v) => {
            onValueChange(v);
            setValue(v);
          }}
          autoFocus
        />
      );
    }
    render(<Step />);
    expect(await screen.findByRole("option", { name: "OpenAI 2 keys" })).toHaveAttribute("aria-selected", "true");
    await user.keyboard("{ArrowDown}{Enter}");
    expect(onValueChange).toHaveBeenCalledWith("groq");
    expect(screen.getByRole("option", { name: "Groq" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("listbox", { name: "Provider" })).toBeInTheDocument();
  });

  it("gives its trigger the hit area of a select, so a phone takes a finger-sized tap", () => {
    render(<ProviderPicker appearance="select" size="sm" providers={many} aria-label="Provider" value="groq" />);
    expect(screen.getByRole("button", { name: "Groq", description: "Provider" })).toHaveClass("relative", "tap-target");
  });

  it("opens from a pill with an option for every provider", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn();
    render(
      <ProviderPicker
        appearance="select"
        size="sm"
        providers={many}
        allLabel="All providers"
        aria-label="Provider"
        value="groq"
        onValueChange={onValueChange}
      />,
    );
    const trigger = screen.getByRole("button", { name: "Groq", description: "Provider" });
    expect(trigger).toHaveTextContent("Groq");
    render(<ProviderPicker appearance="select" providers={many} allLabel="All providers" aria-label="Every provider" value={null} />);
    const all = screen.getByRole("button", { name: "All providers", description: "Every provider" });
    expect(all.firstElementChild).not.toHaveClass("text-fg-tertiary");
    expect(all).toHaveTextContent("All providers");
    await user.click(trigger);
    expect(screen.getByRole("combobox", { name: "Search providers" })).toHaveFocus();
    await user.keyboard("{Home}{Enter}");
    expect(onValueChange).toHaveBeenCalledWith(null);
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });

  it("speaks German", () => {
    render(
      <LocaleProvider locale="de" messages={{ "providerPicker.connected": "Verbunden", "providerPicker.other": "Weitere Anbieter" }}>
        <ProviderPicker providers={providers} aria-label="Anbieter" />
      </LocaleProvider>,
    );
    expect(screen.getByRole("group", { name: "Weitere Anbieter" })).toBeInTheDocument();
  });

  it("shows tiles with each provider's mark, connected first, and continues only on a press", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn();
    const onChoose = vi.fn();
    render(<ProviderPicker appearance="grid" providers={providers} aria-label="Provider" onValueChange={onValueChange} onChoose={onChoose} />);
    const group = screen.getByRole("radiogroup", { name: "Provider" });
    expect(
      within(screen.getByRole("group", { name: "Connected" }))
        .getAllByRole("radio")
        .map((r) => r.textContent),
    ).toEqual(["Anthropic1 key", "OpenAI2 keys"]);
    expect(
      within(screen.getByRole("group", { name: "Other providers" }))
        .getAllByRole("radio")
        .map((r) => r.textContent),
    ).toEqual(["DeepSeek", "Groq", "Together AI"]);
    expect(within(group).getByRole("radio", { name: "OpenAI 2 keys" })).toBeInTheDocument();
    expect(screen.queryByRole("searchbox")).not.toBeInTheDocument();
    await user.click(screen.getByRole("radio", { name: "Groq" }));
    expect(onValueChange).toHaveBeenLastCalledWith("groq");
    expect(onChoose).toHaveBeenCalledWith("groq");
    onChoose.mockClear();
    await user.keyboard("{ArrowRight}");
    expect(onValueChange).toHaveBeenLastCalledWith("togetherai");
    expect(onChoose).not.toHaveBeenCalled();
  });

  it("searches the tiles once there are many providers", async () => {
    const user = userEvent.setup();
    const lettered: ProviderPickerOption[] = Array.from({ length: 12 }, (_, i) => ({ id: `p${i}`, name: `Provider ${String.fromCharCode(65 + i)}` }));
    render(<ProviderPicker appearance="grid" providers={lettered} aria-label="Provider" />);
    expect(screen.getAllByRole("radio")).toHaveLength(12);
    await user.type(screen.getByRole("searchbox", { name: "Search providers" }), "provider c");
    expect(screen.getAllByRole("radio")).toHaveLength(1);
    expect(screen.getByRole("radio", { name: "Provider C" })).toBeInTheDocument();
    await user.clear(screen.getByRole("searchbox", { name: "Search providers" }));
    await user.type(screen.getByRole("searchbox", { name: "Search providers" }), "nothing");
    expect(screen.getByRole("status")).toHaveTextContent("No providers match");
    expect(screen.queryByRole("radio")).not.toBeInTheDocument();
  });

  it("keeps the given order when told to, so a last choice such as Other stays last", () => {
    const servers: ProviderPickerOption[] = [
      { id: "lab-v", name: "vLLM" },
      { id: "lab-o", name: "Ollama" },
      { id: "lab-other", name: "Another server" },
    ];
    const { unmount } = render(<ProviderPicker appearance="grid" ordered providers={servers} aria-label="Server" />);
    expect(screen.getAllByRole("radio").map((r) => r.getAttribute("aria-label") ?? r.textContent)).toEqual(["vLLM", "Ollama", "Another server"]);
    unmount();
    render(<ProviderPicker appearance="grid" providers={servers} aria-label="Server" />);
    expect(screen.getAllByRole("radio").map((r) => r.getAttribute("aria-label") ?? r.textContent)).toEqual(["Another server", "Ollama", "vLLM"]);
  });

  const tileNames = () => screen.getAllByRole("radio").map((r) => r.textContent);

  it("puts what fits best first and finds a provider by its models or its owner", async () => {
    const user = userEvent.setup();
    render(<ProviderPicker appearance="grid" providers={many} aria-label="Provider" />);
    const search = screen.getByRole("searchbox", { name: "Search providers" });
    await user.type(search, "mi");
    expect(tileNames()).toEqual(["MiniMax", "Mistral", "Gemini Enterprise Agent Platform"]);
    expect(screen.getByRole("status")).toHaveTextContent("3 results");
    for (const [word, name] of [
      ["grok", "SpaceX"],
      ["aws", "Amazon Bedrock"],
      ["claude", "Anthropic1 key"],
      ["vertex", "Gemini Enterprise Agent Platform"],
      ["Google Cl", "Gemini Enterprise Agent Platform"],
    ] as const) {
      await user.clear(search);
      await user.type(search, word);
      expect(tileNames()[0]).toBe(name);
    }
  });

  it("takes the first match with Enter, once, and goes on as after a press", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn();
    const onChoose = vi.fn();
    render(<ProviderPicker appearance="grid" providers={many} aria-label="Provider" onValueChange={onValueChange} onChoose={onChoose} autoFocus />);
    await user.keyboard("{Enter}");
    expect(onChoose).not.toHaveBeenCalled();
    await user.keyboard("deep{Enter}");
    expect(onChoose).not.toHaveBeenCalled();
    await user.clear(screen.getByRole("searchbox"));
    await user.keyboard("mist{Enter}");
    expect(onValueChange.mock.calls).toEqual([["mistral"]]);
    expect(onChoose.mock.calls).toEqual([["mistral"]]);
  });

  it("goes from the search to the tiles and back with Down and Up, by rows, and chooses with Enter", async () => {
    const user = userEvent.setup();
    const onChoose = vi.fn();
    const onValueChange = vi.fn();
    const ten: ProviderPickerOption[] = Array.from({ length: 10 }, (_, i) => ({ id: `p${i}`, name: `Provider ${i}` }));
    // Three columns: 0 1 2 / 3 4 5 / 6 7 8 / 9
    const rect = vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
      const i = Number(this.textContent?.replace("Provider ", "") || 0);
      return new DOMRect((i % 3) * 100, Math.floor(i / 3) * 56, 100, 56);
    });
    render(<ProviderPicker appearance="grid" ordered providers={ten} aria-label="Provider" onValueChange={onValueChange} onChoose={onChoose} autoFocus />);
    const tile = (i: number) => screen.getByRole("radio", { name: `Provider ${i}` });
    await user.keyboard("{ArrowDown}");
    expect(tile(0)).toHaveFocus();
    expect(onValueChange).not.toHaveBeenCalled();
    await user.keyboard("{ArrowRight}");
    expect(tile(1)).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(tile(4)).toHaveFocus();
    expect(onValueChange).toHaveBeenLastCalledWith("p4");
    await user.keyboard("{ArrowDown}{ArrowDown}");
    expect(tile(9)).toHaveFocus();
    await user.keyboard("{ArrowDown}");
    expect(tile(9)).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(onChoose.mock.calls).toEqual([["p9"]]);
    await user.keyboard("{ArrowUp}{ArrowUp}{ArrowUp}{ArrowUp}");
    expect(screen.getByRole("searchbox")).toHaveFocus();
    rect.mockRestore();
  });

  it("leaves Enter and Down to an input method that puts a word together", async () => {
    const onChoose = vi.fn();
    render(<ProviderPicker appearance="grid" providers={many} aria-label="Provider" onChoose={onChoose} autoFocus />);
    const search = screen.getByRole("searchbox");
    fireEvent.change(search, { target: { value: "mist" } });
    fireEvent.keyDown(search, { key: "Enter", isComposing: true });
    fireEvent.keyDown(search, { key: "ArrowDown", isComposing: true });
    expect(onChoose).not.toHaveBeenCalled();
    expect(search).toHaveFocus();
  });

  it("keeps its height while one searches, so the field stays under the hand", async () => {
    const user = userEvent.setup();
    const height = vi.spyOn(HTMLElement.prototype, "offsetHeight", "get").mockReturnValue(900);
    const { container } = render(<ProviderPicker appearance="grid" providers={many} aria-label="Provider" autoFocus />);
    const box = container.firstElementChild as HTMLElement;
    await user.keyboard("mist");
    expect(box.style.minHeight).toBe("900px");
    await user.clear(screen.getByRole("searchbox"));
    expect(box.style.minHeight).toBe("");
    height.mockRestore();
  });

  it.each(["grid", "list"] as const)("keeps what always fits in sight, last, whatever is searched (%s)", async (appearance) => {
    const user = userEvent.setup();
    const role = appearance === "grid" ? "radio" : "option";
    render(
      <ProviderPicker
        appearance={appearance}
        providers={[{ id: "other", name: "Another server", fallback: true }, ...many]}
        placeholder="Search server software"
        aria-label="Server"
        autoFocus
      />,
    );
    expect(screen.getAllByRole(role).at(-1)).toHaveTextContent("Another server");
    const left = () => screen.getAllByRole(role).map((r) => r.textContent);
    await user.keyboard("mistral");
    expect(left()).toEqual(["Mistral", "Another server"]);
    await user.keyboard("zzz");
    expect(left()).toEqual(["Another server"]);
  });

  it("is a plain list without a search while there are few to choose from", async () => {
    const user = userEvent.setup();
    const onValueChange = vi.fn();
    render(
      <ProviderPicker
        appearance="select"
        size="sm"
        allLabel="All providers"
        aria-label="Provider"
        providers={providers}
        value="openai"
        onValueChange={onValueChange}
      />,
    );
    const field = screen.getByRole("combobox", { name: "Provider" });
    expect(field).toHaveTextContent("OpenAI");
    await user.click(field);
    expect((await screen.findAllByRole("option")).map((o) => o.textContent)).toEqual([
      "All providers",
      "Anthropic1 key",
      "OpenAI2 keys",
      "DeepSeek",
      "Groq",
      "Together AI",
    ]);
    expect(screen.queryByRole("combobox", { name: "Search providers" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("option", { name: "All providers" }));
    expect(onValueChange).toHaveBeenCalledWith(null);
  });

  it("takes a filter back with its cross and keeps the focus", async () => {
    const user = userEvent.setup();
    function Filter() {
      const [value, setValue] = useState<string | null>("groq");
      return <ProviderPicker appearance="select" allLabel="All providers" aria-label="Provider" providers={many} value={value} onValueChange={setValue} />;
    }
    render(<Filter />);
    await user.click(screen.getByRole("button", { name: "Clear provider" }));
    const field = screen.getByRole("button", { name: "All providers" });
    expect(field).toHaveFocus();
    expect(screen.queryByRole("button", { name: "Clear provider" })).not.toBeInTheDocument();
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });

  it.each([
    ["few", providers],
    ["many", many],
  ])("can be read only, or off with its reason (%s)", async (_, options) => {
    const user = userEvent.setup();
    const field: ProviderPickerProps = { appearance: "select", label: "Provider", allLabel: "All providers", providers: options, value: "groq" };
    const { rerender } = render(<ProviderPicker {...field} readOnly />);
    const find = () => screen.getByLabelText("Provider");
    await user.click(find());
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Clear provider" })).not.toBeInTheDocument();
    if (options === many) expect(find()).not.toHaveAttribute("aria-haspopup");
    rerender(<ProviderPicker {...field} disabled disabledReason="Set by the prompt." />);
    expect(find()).toHaveAccessibleDescription(/Set by the prompt\./);
    await user.click(find());
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });
});
