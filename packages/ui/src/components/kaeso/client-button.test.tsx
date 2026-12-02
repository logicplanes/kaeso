import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { CLIENT_MARK_COLORS, CLIENT_MARKS, ClientButton } from "./client-button.js";
import { PROVIDER_MARKS } from "./provider-marks.js";

describe("ClientButton", () => {
  it("is a button named after the client that draws its mark", async () => {
    const onClick = vi.fn();
    render(<ClientButton client="cursor" aria-label="Grok Build" onClick={onClick} />);
    const button = screen.getByRole("button", { name: "Grok Build" });
    expect(button.querySelector("path")).toHaveAttribute("d", CLIENT_MARKS.cursor);
    await userEvent.click(button);
    expect(onClick).toHaveBeenCalledOnce();
  });

  it("draws Claude's spark in Claude's orange and the others' black-and-white marks in the text colour", () => {
    const { container } = render(<ClientButton client="claude" aria-label="Claude" />);
    expect(container.querySelector("svg")).toHaveClass("text-mark-claude");
    expect(CLIENT_MARK_COLORS).toEqual({ claude: "text-mark-claude", cursor: "text-fg", "github-copilot": "text-fg", chatgpt: "text-fg" });
  });

  it("draws a different mark for every client, and ChatGPT with OpenAI's", () => {
    expect(new Set(Object.values(CLIENT_MARKS)).size).toBe(Object.keys(CLIENT_MARKS).length);
    expect(CLIENT_MARKS.chatgpt).toBe(PROVIDER_MARKS.openai?.d);
  });

  it("is a circle like the header buttons beside it, and takes a forced state for the states page", () => {
    render(<ClientButton client="claude" aria-label="Add to Claude Code" data-force="hover" />);
    const button = screen.getByRole("button", { name: "Add to Claude Code" });
    expect(button).toHaveClass("rounded-pill", "size-32", "tap-target");
    expect(button).toHaveAttribute("data-force", "hover");
  });
});
