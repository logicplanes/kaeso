import { useState } from "react";
import { describe, expect, it, vi } from "vitest";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ModelPickerOption } from "./model-groups.js";
import { ModelPicker, type ModelScope } from "./model-picker.js";

const MODELS: ModelPickerOption[] = [
  { value: "m1", provider: "anthropic", model: "claude-haiku-5-5", name: "Claude Haiku 5.5", context: 1_000_000, price: "$0.10 / $0.50" },
  { value: "m2", provider: "bedrock", model: "anthropic.claude-haiku-5-5-v1:0", name: "Claude Haiku 5.5" },
  { value: "m3", provider: "azure", model: "gpt-5.4", name: "GPT-5.4" },
  { value: "m4", provider: "openai", model: "gpt-5.4", name: "GPT-5.4" },
  { value: "m5", provider: "openai", model: "gpt-4", name: "GPT-4", deprecated: true },
  { value: "m6", provider: "deepseek", model: "deepseek-chat" },
];
const PROVIDERS = [
  { id: "anthropic", name: "Anthropic" },
  { id: "bedrock", name: "Amazon Bedrock" },
  { id: "azure", name: "Azure" },
  { id: "openai", name: "OpenAI" },
  { id: "deepseek", name: "DeepSeek" },
];
const field = () => screen.getByRole("button", { name: "Models" });
const rows = () => screen.queryAllByRole("option").map((o) => o.textContent);
const chips = () =>
  within(screen.getByRole("list"))
    .getAllByRole("listitem")
    .map((c) => c.textContent);
const cross = (name: string) => screen.getByRole("button", { name: `Remove ${name}` });

function Several({
  initial = [],
  onChange,
  ...rest
}: {
  initial?: string[];
  onChange?: (v: string[]) => void;
  disabled?: boolean;
  readOnly?: boolean;
  noneLabel?: string;
}) {
  const [value, setValue] = useState(initial);
  return (
    <ModelPicker
      multiple
      fullWidth
      appearance="default"
      label="Models"
      allLabel="All models"
      options={MODELS}
      providers={PROVIDERS}
      value={value}
      onValueChange={(v) => {
        setValue(v);
        onChange?.(v);
      }}
      {...rest}
    />
  );
}

describe("what a model is called", () => {
  it("leaves out an id that only repeats the name, and names the provider that resells a model under the same name and id", async () => {
    const { rerender } = render(<ModelPicker options={MODELS} providers={PROVIDERS} value="m1" />);
    const says = () => screen.getByRole("button", { description: "Model" });
    expect(says()).toHaveTextContent(/^Claude Haiku 5.5$/);
    rerender(<ModelPicker options={MODELS} providers={PROVIDERS} value="m2" />);
    expect(says()).toHaveTextContent("Claude Haiku 5.5anthropic.claude-haiku-5-5-v1:0");
    rerender(<ModelPicker options={MODELS} providers={PROVIDERS} value="m3" />);
    expect(says()).toHaveTextContent("GPT-5.4Azure");
    rerender(<ModelPicker options={MODELS} providers={PROVIDERS} value="m4" />);
    expect(says()).toHaveTextContent(/^GPT-5.4$/);
    await userEvent.hover(within(says()).getByText("GPT-5.4"));
    expect(await screen.findByRole("tooltip")).toHaveTextContent("OpenAI · gpt-5.4");
  });

  it("marks what was typed in the name, however it was written", async () => {
    render(<ModelPicker options={MODELS} providers={PROVIDERS} />);
    await userEvent.click(screen.getByRole("button", { description: "Model" }));
    await userEvent.keyboard("gpt54");
    const [first] = await screen.findAllByRole("option");
    expect(within(first!).getByText("GPT-5.4", { selector: ".text-fg" })).toBeInTheDocument();
  });
});

describe("a search among deprecated models", () => {
  it("shows them by themselves when one is meant, and says that they are deprecated", async () => {
    render(<ModelPicker options={MODELS} providers={PROVIDERS} />);
    await userEvent.click(screen.getByRole("button", { description: "Model" }));
    await userEvent.keyboard("gpt-4");
    await waitFor(() => expect(rows()[0]).toBe("GPT-4Deprecated"));
    await userEvent.clear(screen.getByRole("combobox", { name: "Search models" }));
    await userEvent.keyboard("gpt");
    await waitFor(() => expect(rows()).toEqual(["GPT-5.4", "GPT-5.4"]));
  });

  it("names the provider one has narrowed it to when nothing there fits", async () => {
    render(<ModelPicker options={MODELS} providers={PROVIDERS} />);
    await userEvent.click(screen.getByRole("button", { description: "Model" }));
    await userEvent.click(screen.getByRole("combobox", { name: "Provider" }));
    await userEvent.click(await screen.findByRole("option", { name: /^DeepSeek/ }));
    await userEvent.type(screen.getByRole("combobox", { name: "Search models" }), "claude");
    expect(screen.getByRole("listbox")).toHaveTextContent("No model of DeepSeek matches");
  });
});

describe("several models in a form", () => {
  it("stand on the field, are read with it, and a first option takes them all back", async () => {
    const onChange = vi.fn();
    render(<Several onChange={onChange} />);
    expect(field()).toHaveTextContent("All models");
    expect(screen.queryByRole("list")).not.toBeInTheDocument();
    await userEvent.click(field());
    expect(screen.getByRole("option", { name: "All models" })).toHaveAttribute("aria-selected", "true");
    await userEvent.click(screen.getByRole("option", { name: /^Claude Haiku 5.5.*0\.50/ }));
    await userEvent.click(screen.getByRole("option", { name: /deepseek-chat/ }));
    expect(chips()).toEqual(["Claude Haiku 5.5", "deepseek-chat"]);
    expect(field()).toHaveAccessibleDescription("Claude Haiku 5.5, deepseek-chat");
    await userEvent.click(screen.getByRole("option", { name: "All models" }));
    expect(onChange).toHaveBeenLastCalledWith([]);
  });

  it("are taken out with their crosses, by mouse back to the field, by keyboard on to the next", async () => {
    const onChange = vi.fn();
    render(<Several initial={["m1", "m3", "m6"]} onChange={onChange} />);
    await userEvent.click(cross("GPT-5.4"));
    expect(onChange).toHaveBeenLastCalledWith(["m1", "m6"]);
    expect(field()).toHaveFocus();
    await userEvent.keyboard("{ArrowLeft}");
    expect(cross("deepseek-chat")).toHaveFocus();
    await userEvent.keyboard("{ArrowLeft}{Backspace}");
    expect(onChange).toHaveBeenLastCalledWith(["m6"]);
    expect(cross("deepseek-chat")).toHaveFocus();
    await userEvent.keyboard("{Delete}");
    expect(onChange).toHaveBeenLastCalledWith([]);
    expect(field()).toHaveFocus();
  });

  it("have no crosses where they can't be changed", async () => {
    const { rerender } = render(<Several initial={["m1"]} disabled />);
    expect(field()).toBeDisabled();
    expect(screen.queryByRole("button", { name: /^Remove/ })).not.toBeInTheDocument();
    rerender(<Several initial={["m1"]} readOnly />);
    await userEvent.click(field());
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Remove/ })).not.toBeInTheDocument();
  });

  it("stay a dozen on the field, the rest counted, and one that left the catalogue keeps its id", () => {
    const many = Array.from({ length: 20 }, (_, i) => ({ value: `v${i}`, provider: "openai", name: `Model ${i}` }));
    render(<ModelPicker multiple fullWidth label="Models" options={many} value={["gone", ...many.map((m) => m.value)]} />);
    expect(chips()).toHaveLength(11);
    expect(chips()[0]).toBe("gone");
    expect(chips().at(-1)).toBe("+11");
  });

  it("leave the field the height it has in a phone's sheet, so the next one keeps its distance", () => {
    render(<Several initial={["m1"]} />);
    expect(screen.getByRole("list", { name: "Chosen models" }).parentElement).toHaveClass("foot:in-data-phone-layer:min-h-44", "items-center");
  });

  it("stand in one line without fullWidth, as in a bar", () => {
    render(<ModelPicker multiple aria-label="Models" options={MODELS} value={["m1", "m6"]} />);
    expect(screen.getByRole("button", { description: "Models" })).toHaveTextContent("Claude Haiku 5.5 +1");
    expect(screen.queryByRole("list")).not.toBeInTheDocument();
  });
});

describe("whole providers", () => {
  it("are chosen beside single models and take theirs over", async () => {
    const onChange = vi.fn();
    function Scope() {
      const [value, setValue] = useState<ModelScope>({ providers: [], models: ["m4", "m6"] });
      return (
        <ModelPicker
          multiple
          wholeProviders
          fullWidth
          label="Models"
          options={MODELS}
          providers={PROVIDERS}
          value={value}
          onValueChange={(v) => {
            setValue(v);
            onChange(v);
          }}
        />
      );
    }
    render(<Scope />);
    await userEvent.click(field());
    await userEvent.click(screen.getByRole("option", { name: /^OpenAI/ }));
    expect(onChange).toHaveBeenLastCalledWith({ providers: ["openai"], models: ["m6"] });
    expect(chips()).toEqual(["OpenAI", "deepseek-chat"]);
    expect(screen.getAllByRole("option", { name: /With OpenAI/ })[0]).toHaveAttribute("aria-disabled", "true");
    await userEvent.click(screen.getByRole("option", { name: "Every provider and model" }));
    expect(onChange).toHaveBeenLastCalledWith({ providers: [], models: [] });
  });
});

describe("a picker that can't be used, or not yet", () => {
  it("says why it is off, under its label or as a tooltip, and stays in the tab order for that", async () => {
    const { unmount } = render(<ModelPicker label="Model" options={MODELS} value="m1" disabled disabledReason="Set by an admin." />);
    expect(screen.getByText("Set by an admin.")).toBeInTheDocument();
    unmount();
    render(<ModelPicker options={MODELS} value="m1" disabled disabledReason="Set by an admin." />);
    await userEvent.tab();
    expect(screen.getByRole("button")).toHaveFocus();
    expect(await screen.findByRole("tooltip")).toHaveTextContent("Set by an admin.");
    await userEvent.keyboard("{Enter}");
    expect(screen.queryByRole("listbox")).not.toBeInTheDocument();
  });

  it("opens while the models are on their way and says so", async () => {
    render(<ModelPicker options={[]} loading />);
    const button = screen.getByRole("button", { description: "Model" });
    expect(button).toHaveAttribute("aria-busy", "true");
    await userEvent.click(button);
    expect(await screen.findByRole("listbox")).toHaveTextContent("Loading…");
  });
});

describe("a list that lost every model it named", () => {
  it("says so, ticks nothing, and gives every model only by a press on it", async () => {
    const onChange = vi.fn();
    const { rerender } = render(<Several noneLabel="No model" onChange={onChange} />);
    expect(field()).toHaveTextContent("No model");
    await userEvent.click(field());
    const all = await screen.findByRole("option", { name: "All models" });
    expect(all).toHaveAttribute("aria-selected", "false");
    await userEvent.click(all);
    expect(onChange).toHaveBeenLastCalledWith([]);
    rerender(<Several onChange={onChange} />);
    expect(field()).toHaveTextContent("All models");
    expect(screen.getByRole("option", { name: "All models" })).toHaveAttribute("aria-selected", "true");
  });
});
