import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ClientButton } from "./client-button.js";

describe("ClientButton", () => {
  it("shows each client's name in a pill while Kaeso holds the client marks back", async () => {
    const onClick = vi.fn();
    render(
      <>
        <ClientButton client="chatgpt" aria-label="Add to ChatGPT" name="ChatGPT" />
        <ClientButton client="claude" aria-label="Add to Claude" name="Claude" onClick={onClick} />
        <ClientButton client="cursor" aria-label="Add to Grok Build" name="Grok Build" />
        <ClientButton client="github-copilot" aria-label="Add to GitHub Copilot" />
      </>,
    );
    const claude = screen.getByRole("button", { name: "Add to Claude" });
    expect(claude).toHaveTextContent(/^Claude$/);
    expect(claude.querySelector("svg")).toBeNull();
    expect(claude).toHaveClass("h-32", "rounded-pill", "px-12");
    expect(screen.getByRole("button", { name: "Add to ChatGPT" })).toHaveTextContent(/^ChatGPT$/);
    expect(screen.getByRole("button", { name: "Add to Grok Build" })).toHaveTextContent(/^Grok Build$/);
    expect(screen.getByRole("button", { name: "Add to GitHub Copilot" })).toHaveTextContent(/^Add to GitHub Copilot$/);
    await userEvent.click(claude);
    expect(onClick).toHaveBeenCalledOnce();
  });

  it("takes a forced state for the states page", () => {
    render(<ClientButton client="chatgpt" aria-label="Add to ChatGPT" name="ChatGPT" data-force="hover" />);
    const button = screen.getByRole("button", { name: "Add to ChatGPT" });
    expect(button).toHaveClass("rounded-pill", "h-32", "tap-target");
    expect(button).toHaveAttribute("data-force", "hover");
  });
});
