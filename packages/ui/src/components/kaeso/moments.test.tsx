import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Button } from "@logicplanes/taso/button";
import { Dialog } from "@logicplanes/taso/dialog";
import { SecretReveal, sdkSnippets } from "./moments.js";

const SECRET = "sk-kso-8rZzM2dDGU5seMyY0G3TFPuTZjhQWXaUQACHBZyM6RMZJQYn";
const SHORT = "sk-kso-8rZzM2…JQYn";
const URL = "https://kaeso.example.com";
const field = (name = "Key") => screen.getByRole("textbox", { name });
const code = () => screen.getByRole("tabpanel");

describe("SecretReveal", () => {
  it("shows the whole key once, and in the code under it only how it begins and ends", async () => {
    const user = userEvent.setup();
    const { container } = render(<SecretReveal secret={SECRET} baseUrl={URL} />);
    expect(field()).toHaveTextContent(SECRET);
    expect(screen.getByRole("tab", { name: ".env" })).toHaveAttribute("aria-selected", "true");
    expect(code()).toHaveTextContent(`KAESO_BASE_URL=${URL}/v1KAESO_API_KEY=${SHORT}`);
    await user.click(screen.getByRole("tab", { name: "Python" }));
    expect(code()).toHaveTextContent('os.environ["KAESO_API_KEY"]');
    expect(container.textContent.split(SECRET)).toHaveLength(2);
  });

  it("copies the code with the whole key in it, and says that it does", async () => {
    const user = userEvent.setup();
    const onCopied = vi.fn();
    render(<SecretReveal secret={SECRET} baseUrl={URL} onCopied={onCopied} />);
    await user.click(screen.getByRole("button", { name: "Copy the full code" }));
    expect(await navigator.clipboard.readText()).toBe(`KAESO_BASE_URL=${URL}/v1\nKAESO_API_KEY=${SECRET}`);
    expect(onCopied).toHaveBeenCalledTimes(1);
  });

  it("puts the whole key on the clipboard when somebody marks the code and copies it by hand", () => {
    const onCopied = vi.fn();
    render(<SecretReveal secret={SECRET} baseUrl={URL} onCopied={onCopied} />);
    const line = code().querySelector("code > :last-child")!;
    window.getSelection()?.selectAllChildren(line);
    const setData = vi.fn();
    fireEvent.copy(line, { clipboardData: { setData } });
    expect(setData).toHaveBeenCalledWith("text/plain", `KAESO_API_KEY=${SECRET}`);
    expect(onCopied).toHaveBeenCalledTimes(1);
  });

  it("leaves a secret too short to shorten as it is", () => {
    render(<SecretReveal secret="sk-kso-1a2b" baseUrl={URL} />);
    expect(code()).toHaveTextContent("KAESO_API_KEY=sk-kso-1a2b");
    expect(screen.getByRole("button", { name: "Copy code" })).toBeInTheDocument();
  });

  it("highlights the .env file's names apart from their values", async () => {
    render(<SecretReveal secret={SECRET} baseUrl={URL} />);
    await waitFor(() => expect(screen.getByText("KAESO_API_KEY")).toHaveClass("text-code-property"));
    expect(screen.getByText(SHORT)).toHaveClass("text-code-string");
  });

  it("has the button say that the secret is shown once, and that it was copied for as long as it stands there", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    const { rerender } = render(<SecretReveal secret={SECRET} />);
    const button = screen.getByRole("button", { name: "Copy key" });
    expect(button).toHaveAccessibleDescription("Shown once. Store it now.");
    await user.click(button);
    vi.advanceTimersByTime(60_000);
    expect(button).toHaveAccessibleName("Copied");
    expect(button).toHaveFocus();
    expect(screen.getByText("Copied", { selector: "[aria-live=polite]" })).toBeInTheDocument();
    rerender(<SecretReveal secret="sk-kso-another" />);
    expect(button).toHaveAccessibleName("Copy key");
    vi.useRealTimers();
  });

  it("selects the secret for a keyboard too, and counts copying it by hand", async () => {
    const user = userEvent.setup();
    const onCopied = vi.fn();
    render(<SecretReveal secret={SECRET} onCopied={onCopied} />);
    await user.tab();
    expect(field()).toHaveFocus();
    expect(window.getSelection()?.toString()).toBe(SECRET);
    await user.copy();
    expect(onCopied).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "Copied" })).toBeInTheDocument();
  });

  it("selects the secret and says so where the browser refuses to copy, until it is copied by hand", async () => {
    const user = userEvent.setup();
    const onCopied = vi.fn();
    const refuse = vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("refused"));
    document.execCommand = () => false;
    render(<SecretReveal secret={SECRET} onCopied={onCopied} />);
    await user.click(screen.getByRole("button", { name: "Copy key" }));
    expect(await screen.findByText("Copying didn't work. The text is selected: copy it by hand.")).toBeInTheDocument();
    expect(onCopied).not.toHaveBeenCalled();
    expect(field()).toHaveFocus();
    expect(window.getSelection()?.toString()).toBe(SECRET);
    await user.copy();
    expect(onCopied).toHaveBeenCalledTimes(1);
    expect(screen.getByText("Shown once. Store it now.")).toBeInTheDocument();
    refuse.mockRestore();
    Reflect.deleteProperty(document, "execCommand");
  });

  it.each([
    ["key", "Copy key", "Key for On-call"],
    ["secret", "Copy secret", "Secret for On-call"],
    ["token", "Copy token", "Token for On-call"],
    ["link", "Copy link", "Link for On-call"],
  ] as const)("calls a %s what it is", (kind, button, name) => {
    render(<SecretReveal kind={kind} secret={SECRET} name="On-call" />);
    expect(screen.getByRole("button", { name: button })).toBeInTheDocument();
    expect(field(name)).toBeInTheDocument();
  });

  it("has the focus on its button when a dialog opens on it, not on the way out", async () => {
    render(
      <Dialog defaultOpen title="Key created" footer={<Button>Done</Button>}>
        <SecretReveal secret={SECRET} baseUrl={URL} />
      </Dialog>,
    );
    await waitFor(() => expect(screen.getByRole("button", { name: "Copy key" })).toHaveFocus());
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
    render(<SecretReveal secret={SECRET} baseUrl={URL} />);
    await user.click(screen.getByRole("tab", { name: "curl" }));
    await user.click(screen.getByRole("button", { name: "Copy the full code" }));
    const command = await navigator.clipboard.readText();
    expect(command.indexOf(`KAESO_API_KEY=${SECRET}`)).toBeGreaterThanOrEqual(0);
    expect(command.indexOf(`KAESO_API_KEY=${SECRET}`)).toBeLessThan(command.indexOf("$KAESO_API_KEY"));
  });

  it("doesn't count a snippet that holds no secret", async () => {
    const user = userEvent.setup();
    const onCopied = vi.fn();
    render(<SecretReveal secret={SECRET} baseUrl={URL} onCopied={onCopied} />);
    await user.click(screen.getByRole("tab", { name: "Python" }));
    await user.click(screen.getByRole("button", { name: "Copy code" }));
    expect(onCopied).not.toHaveBeenCalled();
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
    expect(code()).toHaveTextContent(`Authorization: Bearer ${SHORT}`);
    rerender(<SecretReveal secret={SECRET} baseUrl="https://kaeso.example.com" snippets={false} />);
    expect(screen.queryByRole("tabpanel")).not.toBeInTheDocument();
  });
});
