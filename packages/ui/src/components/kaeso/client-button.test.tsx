import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { CLIENT_MARK_COLORS, CLIENT_MARKS, ClientButton } from "./client-button.js";
import { PROVIDER_MARKS } from "./provider-marks.js";

describe("ClientButton", () => {
  it("is a button named after the client that draws its mark", async () => {
    const onClick = vi.fn();
    render(<ClientButton client="chatgpt" aria-label="Add to ChatGPT" name="ChatGPT" onClick={onClick} />);
    const button = screen.getByRole("button", { name: "Add to ChatGPT" });
    expect(button.querySelector("path")).toHaveAttribute("d", CLIENT_MARKS.chatgpt);
    expect(button).not.toHaveTextContent("ChatGPT");
    await userEvent.click(button);
    expect(onClick).toHaveBeenCalledOnce();
  });

  it("shows the client's name in a pill of the same height where Kaeso holds its mark back", async () => {
    const onClick = vi.fn();
    render(
      <>
        <ClientButton client="claude" aria-label="Add to Claude" name="Claude" onClick={onClick} />
        <ClientButton client="cursor" aria-label="Add to Grok Build" name="Grok Build" />
        <ClientButton client="github-copilot" aria-label="Add to GitHub Copilot" />
      </>,
    );
    const claude = screen.getByRole("button", { name: "Add to Claude" });
    expect(claude).toHaveTextContent(/^Claude$/);
    expect(claude.querySelector("svg")).toBeNull();
    expect(claude).toHaveClass("h-32", "rounded-pill", "px-12");
    expect(screen.getByRole("button", { name: "Add to Grok Build" })).toHaveTextContent(/^Grok Build$/);
    expect(screen.getByRole("button", { name: "Add to GitHub Copilot" })).toHaveTextContent(/^Add to GitHub Copilot$/);
    await userEvent.click(claude);
    expect(onClick).toHaveBeenCalledOnce();
  });

  it("draws ChatGPT's Blossom, OpenAI's mark, in the text colour", () => {
    const { container } = render(<ClientButton client="chatgpt" aria-label="ChatGPT" />);
    expect(container.querySelector("svg")).toHaveClass("text-fg");
    expect(CLIENT_MARK_COLORS).toEqual({ chatgpt: "text-fg" });
    expect(CLIENT_MARKS.chatgpt).toBe(PROVIDER_MARKS.openai?.d);
  });

  it("is a circle like the header buttons beside it, and takes a forced state for the states page", () => {
    render(<ClientButton client="chatgpt" aria-label="Add to ChatGPT" data-force="hover" />);
    const button = screen.getByRole("button", { name: "Add to ChatGPT" });
    expect(button).toHaveClass("rounded-pill", "h-32", "w-32", "tap-target");
    expect(button).toHaveAttribute("data-force", "hover");
  });
});
