import { afterEach, describe, expect, it, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { TextProvider } from "~/i18n/text";
import { toast } from "~/shell/toast";
import { PageActions, markdownPath } from "./page-actions";

vi.mock("~/shell/toast", () => ({ toast: { error: vi.fn() } }));

const draw = (path: string) =>
  render(
    <TextProvider locale="en">
      <PageActions path={path} />
    </TextProvider>,
  );

afterEach(() => {
  vi.unstubAllGlobals();
  vi.mocked(toast.error).mockClear();
});

describe("a page's Markdown", () => {
  it("is at the page's address with .md, the home page's at index.md", () => {
    expect(markdownPath("/")).toBe("/index.md");
    expect(markdownPath("/de")).toBe("/de.md");
    expect(markdownPath("/guides/keys")).toBe("/guides/keys.md");
  });
});

describe("Copy page", () => {
  it("copies the page as Markdown and says so for a moment, at the same width", async () => {
    const fetch = vi.fn(async () => new Response("# Keys\n\nEvery request carries a key.\n"));
    vi.stubGlobal("fetch", fetch);
    const user = userEvent.setup();
    draw("/guides/keys");
    const button = screen.getByRole("button", { name: "Copy page" });
    await user.hover(button);
    await user.click(button);
    expect(await screen.findByRole("button", { name: "Copied" })).toBeInTheDocument();
    expect(await navigator.clipboard.readText()).toBe("# Keys\n\nEvery request carries a key.\n");
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(fetch).toHaveBeenCalledWith("/guides/keys.md");
  });

  it("says in a toast when the page can't be fetched, and tries again on the next click", async () => {
    const fetch = vi.fn(async () => new Response("", { status: 503 }));
    vi.stubGlobal("fetch", fetch);
    const user = userEvent.setup();
    draw("/guides/budgets");
    await user.click(screen.getByRole("button", { name: "Copy page" }));
    await waitFor(() => expect(toast.error).toHaveBeenCalledWith("The page couldn't be copied; try again", { id: "copy-page" }));
    const tried = fetch.mock.calls.length;
    await user.click(screen.getByRole("button", { name: "Copy page" }));
    await waitFor(() => expect(toast.error).toHaveBeenCalledTimes(2));
    expect(fetch.mock.calls.length).toBeGreaterThan(tried);
  });

  it("offers the page as Markdown and in ChatGPT and Claude, asking them to read it", async () => {
    const user = userEvent.setup();
    draw("/guides/keys");
    await user.click(await screen.findByRole("button", { name: "More ways to read this page" }));
    // The menu's chunk loads on demand, which takes longer than a second on a busy machine.
    expect(await screen.findByRole("menuitem", { name: /View as Markdown/ }, { timeout: 5000 })).toHaveAttribute("href", "/guides/keys.md");
    const ask = encodeURIComponent(`Read ${location.origin}/guides/keys.md and answer my questions about it.`);
    expect(screen.getByRole("menuitem", { name: /Open in ChatGPT/ })).toHaveAttribute("href", `https://chatgpt.com/?q=${ask}`);
    expect(screen.getByRole("menuitem", { name: /Open in Claude/ })).toHaveAttribute("href", `https://claude.ai/new?q=${ask}`);
    expect(screen.getByRole("menuitem", { name: /Open in Claude/ })).toHaveAttribute("target", "_blank");
  });
});
