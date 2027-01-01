import { createRef } from "react";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ParameterPanel } from "./parameter-panel.js";

describe("ParameterPanel reasoning and limits", () => {
  it("offers only the efforts a model supports, and sets the summary", async () => {
    const onChange = vi.fn();
    render(
      <ParameterPanel layout="panel" value={{ reasoningEffort: "low" }} onValueChange={onChange} reasoning={["low", "high"]} maxOutputTokensLimit={8192} />,
    );
    await userEvent.click(screen.getByRole("combobox", { name: "Reasoning effort" }));
    expect(screen.queryByRole("option", { name: /Medium/ })).toBeNull();
    await userEvent.click(screen.getByRole("option", { name: /High/ }));
    expect(onChange).toHaveBeenLastCalledWith({ reasoningEffort: "high" });
    await userEvent.click(screen.getByRole("radio", { name: "Detailed" }));
    expect(onChange).toHaveBeenLastCalledWith({ reasoningEffort: "low", reasoningSummary: "detailed" });
  });

  it("offers the summary alone for a model that takes no effort", () => {
    render(<ParameterPanel layout="panel" value={{}} onValueChange={vi.fn()} reasoning={[]} />);
    expect(screen.queryByRole("combobox", { name: "Reasoning effort" })).toBeNull();
    expect(screen.getByRole("radio", { name: "Detailed" })).toBeInTheDocument();
  });

  it("returns effort and summary to the model default", async () => {
    const onChange = vi.fn();
    render(<ParameterPanel value={{ reasoningEffort: "high", reasoningSummary: "off" }} onValueChange={onChange} reasoning />);
    await userEvent.click(screen.getByRole("radio", { name: "Auto" }));
    expect(onChange).toHaveBeenLastCalledWith({ reasoningEffort: "high" });
    await userEvent.click(screen.getByRole("combobox", { name: "Reasoning effort" }));
    await userEvent.click(screen.getByRole("option", { name: "Model default" }));
    expect(onChange).toHaveBeenLastCalledWith({ reasoningSummary: "off" });
  });

  it("takes a positive whole number of output tokens, or none", () => {
    const onChange = vi.fn();
    render(<ParameterPanel value={{}} onValueChange={onChange} sampling={false} instructions={false} />);
    const input = screen.getByRole("spinbutton", { name: "Max output tokens" });
    fireEvent.change(input, { target: { value: "1024.6" } });
    expect(onChange).toHaveBeenLastCalledWith({ maxOutputTokens: 1025 });
    fireEvent.change(input, { target: { value: "0" } });
    expect(onChange).toHaveBeenLastCalledWith({ maxOutputTokens: undefined });
    fireEvent.change(input, { target: { value: "" } });
    expect(onChange).toHaveBeenLastCalledWith({ maxOutputTokens: undefined });
  });

  it("moves top P with the keyboard", () => {
    const onChange = vi.fn();
    render(<ParameterPanel value={{ topP: 0.5 }} onValueChange={onChange} instructions={false} />);
    const slider = screen.getAllByRole("slider")[1]!;
    fireEvent.keyDown(slider, { key: "ArrowRight" });
    expect(onChange).toHaveBeenLastCalledWith({ topP: 0.51 });
  });
});

describe("ParameterPanel with a trigger", () => {
  it("has one title and one way out", async () => {
    render(<ParameterPanel value={{}} onValueChange={vi.fn()} defaultOpen trigger={<button type="button">Open</button>} />);
    const dialog = await screen.findByRole("dialog", { name: "Parameters" });
    expect(dialog.querySelectorAll("h2")).toHaveLength(1);
    expect(screen.getAllByRole("button", { name: "Close" })).toHaveLength(1);
  });
  it("opens in a popover from its trigger, named Parameters unless titled", async () => {
    const onOpenChange = vi.fn();
    const { rerender } = render(
      <ParameterPanel value={{}} onValueChange={vi.fn()} onOpenChange={onOpenChange} trigger={<button type="button">Parameters</button>} />,
    );
    await userEvent.click(screen.getByRole("button", { name: "Parameters" }));
    expect(onOpenChange).toHaveBeenCalledWith(true);
    expect(await screen.findByRole("dialog", { name: "Parameters" })).toBeInTheDocument();
    rerender(<ParameterPanel value={{}} onValueChange={vi.fn()} open title="Settings" trigger={<button>Tune</button>} side="top" align="start" />);
    expect(await screen.findByRole("dialog", { name: "Settings" })).toBeInTheDocument();
    render(<ParameterPanel value={{}} onValueChange={vi.fn()} defaultOpen title="Defaults" trigger={<button type="button">Defaults</button>} />);
    expect(await screen.findByRole("dialog", { name: "Defaults" })).toBeInTheDocument();
  });
});

describe("ParameterPanel's ref with a trigger", () => {
  it("reaches the open popover", async () => {
    const ref = createRef<HTMLDivElement>();
    render(<ParameterPanel ref={ref} value={{}} onValueChange={vi.fn()} defaultOpen trigger={<button type="button">Tune</button>} />);
    expect(ref.current).toBe(await screen.findByRole("dialog", { name: "Parameters" }));
  });
});
