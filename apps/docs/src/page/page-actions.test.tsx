import { afterEach, describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { TextProvider } from "~/i18n/text";
import { toast } from "~/shell/toast";
import { forgetInstallAddress, useInstallAddress } from "./install-address";
import { PageActions, markdownPath } from "./page-actions";

vi.mock("~/shell/toast", () => ({ toast: { error: vi.fn() } }));

const draw = (path: string, examples = false) =>
  render(
    <TextProvider locale="en">
      <PageActions path={path} examples={examples} />
    </TextProvider>,
  );

// Until a menu's code has loaded, a button without it stands in and remembers a click. A press and a release can fall
// around the moment the real one takes its place, so this clicks the one that is there in one step.
const clickNow = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

afterEach(() => {
  vi.unstubAllGlobals();
  vi.mocked(toast.error).mockClear();
  localStorage.clear();
  forgetInstallAddress();
});

describe("a page's Markdown", () => {
  it("is at the page's address with .md, the home page's at index.md", () => {
    expect(markdownPath("/")).toBe("/index.md");
    expect(markdownPath("/de")).toBe("/de.md");
    expect(markdownPath("/guides/keys")).toBe("/guides/keys.md");
  });
});

describe("Your address", () => {
  function Shown() {
    return <output>{useInstallAddress()?.origin ?? "the example"}</output>;
  }
  const drawWithExamples = () =>
    render(
      <TextProvider locale="en">
        <PageActions path="/guides/keys" examples />
        <Shown />
      </TextProvider>,
    );

  it("is offered only on a page whose examples name the address", () => {
    draw("/guides/keys");
    expect(screen.queryByRole("button", { name: "Your address" })).not.toBeInTheDocument();
  });

  it("takes the address a reader types, refuses what isn't one, and gives the example back", async () => {
    const user = userEvent.setup();
    drawWithExamples();
    clickNow("Your address");
    const field = await screen.findByRole("textbox", { name: "Address" }, { timeout: 5000 });
    expect(screen.getByText("Examples on every page use it in place of kaeso.example.com. It stays in this browser.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Use this address" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Use the example" })).toBeDisabled();
    await user.click(field);
    await user.paste("not an address");
    expect(screen.getByRole("button", { name: "Use this address" })).toBeDisabled();
    await user.clear(field);
    await user.paste("ai.acme.example");
    await user.keyboard("{Enter}");
    expect(screen.getByRole("status")).toHaveTextContent("https://ai.acme.example");
    await waitFor(() => expect(screen.queryByRole("textbox", { name: "Address" })).not.toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Your address" }));
    expect(await screen.findByRole("textbox", { name: "Address" })).toHaveValue("ai.acme.example");
    await user.click(screen.getByRole("button", { name: "Use the example" }));
    expect(screen.getByRole("status")).toHaveTextContent("the example");
  });

  it("shows a plain HTTP address in full", async () => {
    localStorage.setItem("kaeso-docs:address", "http://localhost:8080");
    drawWithExamples();
    clickNow("Your address");
    expect(await screen.findByRole("textbox", { name: "Address" }, { timeout: 5000 })).toHaveValue("http://localhost:8080");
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
    draw("/guides/keys");
    clickNow("More ways to read this page");
    // The menu's chunk loads on demand, which takes longer than a second on a busy machine.
    expect(await screen.findByRole("menuitem", { name: /View as Markdown/ }, { timeout: 5000 })).toHaveAttribute("href", "/guides/keys.md");
    const ask = encodeURIComponent(`Read ${location.origin}/guides/keys.md and answer my questions about it.`);
    expect(screen.getByRole("menuitem", { name: /Open in ChatGPT/ })).toHaveAttribute("href", `https://chatgpt.com/?q=${ask}`);
    expect(screen.getByRole("menuitem", { name: /Open in Claude/ })).toHaveAttribute("href", `https://claude.ai/new?q=${ask}`);
    expect(screen.getByRole("menuitem", { name: /Open in Claude/ })).toHaveAttribute("target", "_blank");
  });
});
