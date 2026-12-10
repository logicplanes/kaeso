import { describe, expect, it, vi } from "vitest";
import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ClientButton } from "./client-button.js";
import { ProviderBadge } from "./identity.js";
import { SourceBadge } from "./source-badge.js";
import { lazyModulesSettled } from "../../utils/lazy-module.js";

// Kaeso holds every AI company's mark back for now. These stand-ins show that a mark restored once its owner allows it is
// drawn again without changing a component.
const { SQUARE, DISC } = vi.hoisted(() => ({ SQUARE: "M4 4h16v16H4z", DISC: "M12 4a8 8 0 1 1 0 16 8 8 0 0 1 0-16z" }));
vi.mock("./client-marks.js", () => ({ CLIENT_MARKS: { chatgpt: SQUARE }, CLIENT_MARK_COLORS: { chatgpt: "text-fg" } }));
vi.mock("./vendor-mark-keys.js", () => ({ VENDOR_MARK_KEYS: new Set(["meta"]) }));
vi.mock("./vendor-marks.js", () => ({ VENDOR_MARKS: { meta: { d: DISC, color: "text-fg" } } }));
vi.mock("./source-marks.js", () => ({ SOURCE_MARKS: { gemini_cli: SQUARE }, SOURCE_MARK_LOOKS: {} }));

describe("a mark that comes back", () => {
  it("draws a client's mark in a circle like the header buttons, named by its label and tooltip", async () => {
    const onClick = vi.fn();
    render(<ClientButton client="chatgpt" aria-label="Add to ChatGPT" name="ChatGPT" onClick={onClick} data-force="hover" />);
    const button = screen.getByRole("button", { name: "Add to ChatGPT" });
    expect(button.querySelector("path")).toHaveAttribute("d", SQUARE);
    expect(button.querySelector("svg")).toHaveClass("size-16", "text-fg");
    expect(button).not.toHaveTextContent("ChatGPT");
    expect(button).toHaveClass("rounded-pill", "h-32", "w-32", "tap-target");
    expect(button).toHaveAttribute("data-force", "hover");
    await userEvent.click(button);
    expect(onClick).toHaveBeenCalledOnce();
  });

  it("loads a maker's mark for a row about one of its models, the tile empty until it arrives", async () => {
    render(<ProviderBadge provider="amazon-bedrock" name="Amazon Bedrock" model="us.meta.llama4-maverick-17b-instruct-v1:0" />);
    const tile = screen.getByRole("img", { name: "Meta model on Amazon Bedrock" });
    expect(tile).toHaveTextContent(/^$/);
    expect(tile.querySelector("svg")).toBeNull();
    await act(() => lazyModulesSettled());
    expect(screen.getByRole("img", { name: "Meta model on Amazon Bedrock" }).querySelector("path")).toHaveAttribute("d", DISC);
  });

  it("draws a source's mark in the text colour when it has no colours of its own", () => {
    render(<SourceBadge kind="gemini_cli" />);
    const tile = screen.getByRole("img", { name: "Gemini CLI" });
    expect(tile.querySelector("path")).toHaveAttribute("d", SQUARE);
    expect(tile.querySelector("svg")).toHaveClass("text-fg");
  });
});
