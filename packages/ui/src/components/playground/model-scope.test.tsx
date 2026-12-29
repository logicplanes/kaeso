import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ModelPickerOption } from "./model-groups.js";
import { ModelPicker, type ModelScope } from "./model-picker.js";

const providers = [
  { id: "openai", name: "OpenAI" },
  { id: "anthropic", name: "Anthropic", connected: true },
  { id: "deepseek", name: "DeepSeek" },
  { id: "elevenlabs", name: "ElevenLabs", searchOnly: true },
];

const models: ModelPickerOption[] = [
  { value: "m-opus", provider: "anthropic", model: "claude-opus-5-5", name: "Claude Opus 5.5" },
  { value: "m-sonnet", provider: "anthropic", model: "claude-sonnet-5-5", name: "Claude Sonnet 5.5" },
  { value: "m-flash", provider: "deepseek", model: "deepseek-flash" },
  { value: "m-old", provider: "openai", model: "gpt-4", name: "GPT-4", deprecated: true },
  { value: "m-gpt", provider: "openai", model: "gpt-5", name: "GPT-5" },
];

const open = async (user: ReturnType<typeof userEvent.setup>, trigger = () => screen.getByRole("button", { name: /^Counts requests to/ })) => {
  await user.click(trigger());
  return screen.findByRole("listbox");
};

const scope = () => screen.getByRole("button", { description: "Scope" });

function Controlled({ initial, onChange }: { initial?: ModelScope; onChange?: (v: ModelScope) => void }) {
  const [value, setValue] = useState<ModelScope>(initial ?? { providers: [], models: [] });
  return (
    <ModelPicker
      multiple
      wholeProviders
      fullWidth
      appearance="default"
      label="Counts requests to"
      providers={providers}
      options={models}
      value={value}
      onValueChange={(v) => {
        setValue(v);
        onChange?.(v);
      }}
    />
  );
}

const groupNames = (list: HTMLElement) =>
  within(list)
    .getAllByRole("group")
    .map((g) => document.getElementById(g.getAttribute("aria-labelledby") ?? "")?.textContent ?? "");

describe("ModelPicker with whole providers, as a limit counts them", () => {
  it("reads every provider and model until something is chosen", () => {
    render(<Controlled />);
    expect(screen.getByRole("button", { name: /Counts requests to/ })).toHaveTextContent("Every provider and model");
    expect(screen.queryByRole("list", { name: "Chosen providers and models" })).not.toBeInTheDocument();
  });

  it("lists providers, then each provider's models with names and ids, connected providers first", async () => {
    const user = userEvent.setup();
    render(<Controlled />);
    const list = await open(user);
    expect(groupNames(list)).toEqual(["Providers", "Anthropic", "DeepSeek", "OpenAI"]);
    expect(within(list).getByRole("option", { name: "Claude Opus 5.5" })).toBeInTheDocument();
    expect(within(list).queryByRole("option", { name: /GPT-4/ }), "deprecated models stay out until asked for").not.toBeInTheDocument();
    expect(within(list).getByRole("option", { name: "Every provider and model" })).toHaveAttribute("aria-selected", "true");
    await user.click(screen.getByRole("switch", { name: "Show deprecated" }));
    expect(within(screen.getByRole("listbox")).getByRole("option", { name: /GPT-4/ })).toHaveTextContent("Deprecated");
  });

  it("lists a search-only provider once the search finds it", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Controlled onChange={onChange} />);
    const list = await open(user);
    expect(within(list).queryByRole("option", { name: /ElevenLabs/ })).not.toBeInTheDocument();
    await user.keyboard("eleven");
    await user.click(within(screen.getByRole("listbox")).getByRole("option", { name: /Eleven\s*Labs/ }));
    expect(onChange).toHaveBeenLastCalledWith({ providers: ["elevenlabs"], models: [] });
    await user.clear(screen.getByRole("combobox"));
    expect(within(screen.getByRole("listbox")).getByRole("option", { name: /ElevenLabs/ }), "a chosen one stays listed").toBeInTheDocument();
  });

  it("chooses providers and models as removable chips, and a provider takes over its models", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Controlled onChange={onChange} />);
    const list = await open(user);
    await user.click(within(list).getByRole("option", { name: /Claude Opus 5.5/ }));
    await user.click(within(list).getByRole("option", { name: /deepseek-flash/ }));
    expect(onChange).toHaveBeenLastCalledWith({ providers: [], models: ["m-opus", "m-flash"] });
    await user.click(within(list).getByRole("option", { name: /^Anthropic/ }));
    expect(onChange).toHaveBeenLastCalledWith({ providers: ["anthropic"], models: ["m-flash"] });
    const sonnet = within(list).getByRole("option", { name: /Claude Sonnet 5.5/ });
    expect(sonnet).toHaveAttribute("aria-disabled", "true");
    expect(sonnet).toHaveTextContent("With Anthropic");
    await user.keyboard("{Escape}");

    const chips = screen.getByRole("list", { name: "Chosen providers and models" });
    expect(
      within(chips)
        .getAllByRole("listitem")
        .map((c) => c.textContent),
    ).toEqual(["Anthropic", "deepseek-flash"]);
    expect(screen.getByRole("button", { name: /Counts requests to/ })).toHaveAccessibleDescription("Anthropic, deepseek-flash");
    await user.click(within(chips).getByRole("button", { name: "Remove Anthropic" }));
    expect(onChange).toHaveBeenLastCalledWith({ providers: [], models: ["m-flash"] });
    expect(screen.getByRole("button", { name: /Counts requests to/ })).toHaveAccessibleDescription("deepseek-flash");
  });

  it("searches by name, id and provider, and clears the choice with the first option", async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Controlled initial={{ providers: ["openai"], models: ["m-old"] }} onChange={onChange} />);
    const list = await open(user);
    expect(within(list).getByRole("option", { name: /GPT-4/ }), "a chosen deprecated model stays").toBeInTheDocument();
    await user.keyboard("flash");
    expect(
      within(list)
        .getAllByRole("option")
        .map((o) => o.textContent),
    ).toEqual(["deepseek-flash"]);
    await user.clear(screen.getByRole("combobox"));
    await user.keyboard("zzz");
    expect(list).toHaveTextContent("No provider or model matches");
    await user.clear(screen.getByRole("combobox"));
    await user.click(within(list).getByRole("option", { name: "Every provider and model" }));
    expect(onChange).toHaveBeenLastCalledWith({ providers: [], models: [] });
  });

  it("keeps its chips but offers no removal when turned off, and works uncontrolled", async () => {
    const { unmount } = render(
      <ModelPicker
        multiple
        wholeProviders
        fullWidth
        appearance="default"
        aria-label="Scope"
        providers={providers}
        options={models}
        value={{ providers: ["deepseek"], models: [] }}
        disabled
      />,
    );
    expect(scope()).toBeDisabled();
    expect(screen.queryByRole("button", { name: "Remove DeepSeek" })).not.toBeInTheDocument();
    unmount();
    const user = userEvent.setup();
    const onValueChange = vi.fn();
    render(
      <ModelPicker
        multiple
        wholeProviders
        fullWidth
        appearance="default"
        aria-label="Scope"
        allLabel="Every request"
        providers={providers}
        options={models}
        onValueChange={onValueChange}
      />,
    );
    expect(scope()).toHaveTextContent("Every request");
    const list = await open(user, scope);
    await user.click(within(list).getByRole("option", { name: /^OpenAI/ }));
    expect(onValueChange).toHaveBeenLastCalledWith({ providers: ["openai"], models: [] });
    expect(within(screen.getByRole("list", { name: "Chosen providers and models" })).getByText("OpenAI")).toBeInTheDocument();
  });
});
