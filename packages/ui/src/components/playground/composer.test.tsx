import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Composer } from "./composer.js";

const box = () => screen.getByRole("textbox", { name: "Prompt" });

describe("Composer says what it waits for", () => {
  it("answers Enter while a response arrives, and stops saying so once it ended or the prompt is gone", async () => {
    const onSubmit = vi.fn();
    const { rerender } = render(<Composer streaming onSubmit={onSubmit} />);
    const said = () =>
      screen
        .queryAllByRole("status")
        .map((s) => s.textContent)
        .join("");
    await userEvent.type(box(), "{Enter}");
    expect(said()).toBe("");
    await userEvent.type(box(), "Shorter, please");
    expect(said()).toBe("");
    await userEvent.keyboard("{Enter}");
    expect(said()).toBe("Stop the response to send this");
    expect(onSubmit).not.toHaveBeenCalled();
    await userEvent.clear(box());
    expect(said()).toBe("");
    await userEvent.type(box(), "Shorter, please{Enter}");
    rerender(<Composer onSubmit={onSubmit} />);
    expect(said()).toBe("");
    await userEvent.keyboard("{Enter}");
    expect(onSubmit).toHaveBeenCalledWith("Shorter, please");
  });

  it("says why it is off in the placeholder's place, to screen readers and on Send", () => {
    const { rerender } = render(<Composer disabled disabledReason="Choose a model" placeholder="Send a prompt" />);
    expect(box()).toBeDisabled();
    expect(box()).toHaveAttribute("placeholder", "Choose a model");
    expect(box()).toHaveAccessibleDescription("Choose a model");
    expect(screen.getByRole("button", { name: "Send" })).toHaveAccessibleDescription("Choose a model");
    rerender(<Composer disabledReason="Choose a model" placeholder="Send a prompt" />);
    expect(box()).toHaveAttribute("placeholder", "Send a prompt");
    expect(box()).not.toHaveAccessibleDescription();
  });
});

describe("Composer keeps its place", () => {
  it("leaves the cursor in the text when Send, Stop or Attach is clicked, and only then", async () => {
    const onSubmit = vi.fn();
    const { rerender } = render(<Composer onSubmit={onSubmit} onAttach={() => undefined} />);
    await userEvent.type(box(), "Hi");
    await userEvent.click(screen.getByRole("button", { name: "Attach files" }));
    expect(box()).toHaveFocus();
    await userEvent.click(screen.getByRole("button", { name: "Send" }));
    expect(onSubmit).toHaveBeenCalledWith("Hi");
    expect(box()).toHaveFocus();
    rerender(<Composer streaming onAttach={() => undefined} />);
    await userEvent.click(screen.getByRole("button", { name: "Stop" }));
    expect(box()).toHaveFocus();
    box().blur();
    await userEvent.click(screen.getByRole("button", { name: "Stop" }));
    expect(screen.getByRole("button", { name: "Stop" })).toHaveFocus();
  });
});

describe("Composer's height", () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it("follows the lines as the box gets narrower, up to its most lines", async () => {
    let resized: (() => void) | undefined;
    vi.stubGlobal(
      "ResizeObserver",
      class {
        constructor(run: (entries: never[]) => void) {
          resized = () => run([]);
        }
        observe() {}
        unobserve() {}
        disconnect() {}
      },
    );
    let lines = 2;
    vi.spyOn(HTMLElement.prototype, "scrollHeight", "get").mockImplementation(() => lines * 20 + 16);
    render(<Composer defaultValue="Two lines of it" maxRows={4} />);
    Object.assign(box().style, { lineHeight: "20px", paddingTop: "12px", paddingBottom: "4px" });
    resized?.();
    await vi.waitFor(() => expect(box().style.height).toBe("56px"));
    lines = 3;
    resized?.();
    await vi.waitFor(() => expect(box().style.height).toBe("76px"));
    lines = 9;
    fireEvent.change(box(), { target: { value: "Nine lines of it" } });
    expect(box().style.height).toBe("96px");
  });
});
