import { fireEvent, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { ORG, signedIn } from "~/test/fixtures";
import { renderApp } from "~/test/render";
import { waiting } from "./palette-store";

const PLACEHOLDER = "Search pages, projects and members";

describe("the command palette before it has loaded", () => {
  it("opens its window at once, shows in it what is typed, and closes it with Escape, before the code is there", async () => {
    signedIn();
    await renderApp(`/orgs/${ORG}/projects`);
    await screen.findByRole("navigation", { name: "Console" });
    await waitFor(() => expect(waiting.Window).toBeDefined());
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    const pending = screen.getByRole("dialog", { name: "Command palette" });
    expect(pending).toHaveAttribute("aria-busy", "true");
    expect(screen.queryByPlaceholderText(PLACEHOLDER)).not.toBeInTheDocument();
    fireEvent.keyDown(window, { key: "k" });
    expect(pending).toHaveTextContent("k");
    const enter = new KeyboardEvent("keydown", { key: "Enter", cancelable: true });
    window.dispatchEvent(enter);
    expect(enter.defaultPrevented).toBe(true);
    expect(pending).toBeInTheDocument();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("keeps what is typed while it loads, leaves out shortcuts and starts empty the next time", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await screen.findByRole("navigation", { name: "Console" });
    fireEvent.keyDown(window, { key: "k", metaKey: true });
    fireEvent.keyDown(window, { key: "k" });
    fireEvent.keyDown(window, { key: "e" });
    fireEvent.keyDown(window, { key: "x" });
    fireEvent.keyDown(window, { key: "Backspace" });
    fireEvent.keyDown(window, { key: "Shift" });
    fireEvent.keyDown(window, { key: "y", altKey: true });
    fireEvent.keyDown(window, { key: "y", ctrlKey: true });
    fireEvent.keyDown(window, { key: "y", metaKey: true });
    fireEvent.keyDown(window, { key: "y" });
    const input = await screen.findByPlaceholderText(PLACEHOLDER);
    await waitFor(() => expect(input).toHaveValue("key"));
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByPlaceholderText(PLACEHOLDER)).not.toBeInTheDocument());
    await user.keyboard("{Meta>}k{/Meta}");
    expect(await screen.findByPlaceholderText(PLACEHOLDER)).toHaveValue("");
  });

  it("keeps what is typed before the field has focus, and goes on in the field", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await screen.findByRole("navigation", { name: "Console" });
    await user.keyboard("{Meta>}k{/Meta}");
    const input = await screen.findByPlaceholderText(PLACEHOLDER);
    input.blur();
    expect(input).not.toHaveFocus();
    await user.keyboard("ke");
    expect(input).toHaveValue("ke");
    input.focus();
    await user.keyboard("ys");
    expect(input).toHaveValue("keys");
  });

  it("opens from a field that keeps its keys to itself, and closes with the same keys", async () => {
    signedIn();
    await renderApp(`/orgs/${ORG}/projects`);
    const rail = await screen.findByRole("navigation", { name: "Console" });
    await waitFor(() => expect(waiting.Window).toBeDefined());
    const keeps = (e: Event) => e.stopPropagation();
    rail.addEventListener("keydown", keeps);
    const search = within(rail).getByRole("button", { name: "Search" });
    fireEvent.keyDown(search, { key: "k", metaKey: true });
    expect(screen.getByRole("dialog", { name: "Command palette" })).toBeInTheDocument();
    fireEvent.keyDown(search, { key: "k", metaKey: true });
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    // Other keys with it stay the page's.
    const copy = new KeyboardEvent("keydown", { key: "c", metaKey: true, cancelable: true });
    window.dispatchEvent(copy);
    expect(copy.defaultPrevented).toBe(false);
    rail.removeEventListener("keydown", keeps);
  });

  it("has each letter in the field before the next one, which may land there already", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    await screen.findByRole("navigation", { name: "Console" });
    await user.keyboard("{Meta>}k{/Meta}");
    const input = await screen.findByPlaceholderText<HTMLInputElement>(PLACEHOLDER);
    // Both keys in one go, as fast typing sends them: React has no turn between them.
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "k", cancelable: true }));
    expect(input).toHaveValue("k");
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Backspace", cancelable: true }));
    expect(input).toHaveValue("");
  });

  it("takes every letter after a click on Search in the sidebar, whose own rows a letter leads to", async () => {
    signedIn();
    const { user } = await renderApp(`/orgs/${ORG}/projects`);
    const rail = await screen.findByRole("navigation", { name: "Console" });
    const search = within(rail).getByRole("button", { name: "Search" });
    search.focus();
    // The sidebar's keys arrive once the page rests.
    await waitFor(() => {
      fireEvent.keyDown(search, { key: "p" });
      expect(search).not.toHaveFocus();
    });
    fireEvent.click(search);
    search.focus();
    for (const key of "providers") fireEvent.keyDown(document.activeElement ?? search, { key });
    await user.keyboard("{Shift}");
    expect(await screen.findByPlaceholderText(PLACEHOLDER)).toHaveValue("providers");
  });
});
