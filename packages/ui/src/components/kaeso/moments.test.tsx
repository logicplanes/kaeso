import { describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { SecretReveal, sdkSnippets } from "./moments.js";

const SECRET = "sk-kso-test-0123456789abcdef";

describe("SecretReveal", () => {
  it("puts the gateway's URL and the key in a .env file and has the SDK snippets read the key from the environment", () => {
    render(<SecretReveal secret={SECRET} baseUrl="https://kaeso.example.com" />);
    expect(screen.getByRole("textbox", { name: "Key" })).toHaveTextContent(SECRET);
    expect(screen.getByRole("tab", { name: ".env" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByText("KAESO_BASE_URL=https://kaeso.example.com/v1")).toBeInTheDocument();
    expect(screen.getByText(`KAESO_API_KEY=${SECRET}`)).toBeInTheDocument();
    expect(screen.getByRole("tab", { name: "Python" })).toBeInTheDocument();
  });

  it("highlights the .env file's names apart from their values", async () => {
    render(<SecretReveal secret={SECRET} baseUrl="https://kaeso.example.com" />);
    await waitFor(() => expect(screen.getByText("KAESO_API_KEY")).toHaveClass("text-code-property"));
    expect(screen.getByText(SECRET, { selector: "code span span" })).toHaveClass("text-code-string");
  });

  it("warns that the key is shown once before the button that copies it", () => {
    render(<SecretReveal secret={SECRET} baseUrl="https://kaeso.example.com" snippets={false} />);
    const warning = screen.getByText("Shown once. Store it now.");
    const copy = screen.getByRole("button", { name: "Copy key" });
    expect(warning.compareDocumentPosition(copy) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("keeps every line of the SDK snippets short enough to read without scrolling, with a full key in it", () => {
    const key = "sk-kso-8rZzM2dDGU5seMyY0G3TFPuTZjhQWXaUQACHBZyM6RMZJQYn";
    for (const tab of sdkSnippets({ baseUrl: "https://kaeso.example.com", apiKey: key, model: "claude-sonnet-4-5" })) {
      expect(tab.code).toContain(key);
      for (const line of tab.code.split("\n")) expect(line.length, `${tab.label}: ${line}`).toBeLessThanOrEqual(80);
    }
  });

  it("gives a curl command that works as pasted: it sets the key it reads", async () => {
    const user = userEvent.setup();
    render(<SecretReveal secret={SECRET} baseUrl="https://kaeso.example.com" />);
    await user.click(screen.getByRole("tab", { name: "curl" }));
    const command = screen.getByRole("tabpanel").textContent ?? "";
    expect(command.indexOf(`KAESO_API_KEY=${SECRET}`)).toBeGreaterThanOrEqual(0);
    expect(command.indexOf(`KAESO_API_KEY=${SECRET}`)).toBeLessThan(command.indexOf("$KAESO_API_KEY"));
  });

  it("counts the secret as copied by hand and inside a snippet that holds it, and not by one without it", async () => {
    const user = userEvent.setup();
    const onCopied = vi.fn();
    render(<SecretReveal secret={SECRET} baseUrl="https://kaeso.example.com" onCopied={onCopied} />);
    await user.click(screen.getByRole("tab", { name: "Python" }));
    await user.click(screen.getByRole("button", { name: "Copy code" }));
    expect(onCopied).not.toHaveBeenCalled();
    await user.click(screen.getByRole("tab", { name: ".env" }));
    await user.click(screen.getByRole("button", { name: /Copy code|Copied/ }));
    expect(onCopied).toHaveBeenCalledTimes(1);
    await user.click(screen.getByRole("textbox", { name: "Key" }));
    await user.copy();
    expect(onCopied).toHaveBeenCalledTimes(2);
  });

  it("shows other snippets, or none", () => {
    const { rerender } = render(
      <SecretReveal
        secret={SECRET}
        baseUrl="https://kaeso.example.com"
        snippets={[{ label: "curl", lang: "bash", code: `curl -H "Authorization: Bearer ${SECRET}"` }]}
      />,
    );
    expect(screen.queryByRole("tab", { name: "Python" })).not.toBeInTheDocument();
    expect(screen.getByText(/Authorization: Bearer/)).toBeInTheDocument();
    rerender(<SecretReveal secret={SECRET} baseUrl="https://kaeso.example.com" snippets={false} />);
    expect(screen.queryByText(/Authorization: Bearer/)).not.toBeInTheDocument();
  });
});
