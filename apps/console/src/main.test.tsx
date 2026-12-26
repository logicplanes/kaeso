import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, screen } from "@testing-library/react";
import type { Root } from "react-dom/client";
import { signedIn, whoAmI } from "~/test/fixtures";
import account from "~/i18n/locales/de/account.json";

// The console starts itself, so nothing here holds its root: left running, it would draw on after the test's window is gone.
const roots = vi.hoisted(() => [] as Root[]);
vi.mock("react-dom/client", async (importOriginal) => {
  const client = await importOriginal<typeof import("react-dom/client")>();
  return {
    ...client,
    createRoot: (...args: Parameters<typeof client.createRoot>) => {
      const root = client.createRoot(...args);
      roots.push(root);
      return root;
    },
  };
});

afterEach(() => {
  act(() => roots.splice(0).forEach((root) => root.unmount()));
  cleanup();
  delete (window as { kaesoShell?: unknown }).kaesoShell;
  document.body.replaceChildren();
});

// Earlier versions of the app for Mac offer `kaesoShell.tabs`, a member the console no longer reads: such an app draws no tabs
// either, and its back and forward buttons follow the web view's own history.
describe("the console at start in an app that still offers tabs", () => {
  it("draws the page alone, in the person's language, and tells the app nothing about tabs", async () => {
    signedIn({ session: whoAmI({ locale: "de" }) });
    localStorage.setItem("kaeso:locale", "de");
    window.history.replaceState(null, "", "/settings/account/profile");
    const post = vi.fn<(message: { type?: string }) => void>();
    Object.assign(window, { kaesoShell: Object.freeze({ platform: "macos", tabs: Object.freeze({ saved: null }), post }) });
    const root = document.createElement("div");
    root.id = "root";
    // What index.html and boot.js leave for the first page in a small window; this start has to clear it away like a browser's.
    const shape = document.createElement("div");
    shape.id = "boot";
    document.body.append(root, shape);
    document.documentElement.dataset["boot"] = "list";
    await import("./main");
    expect(await screen.findByText(account["account.deleteHint"], {}, { timeout: 10_000 })).toBeInTheDocument();
    expect(shape.isConnected).toBe(false);
    expect(document.documentElement).not.toHaveAttribute("data-boot");
    expect(screen.queryByRole("tablist", { name: "Tabs" })).not.toBeInTheDocument();
    expect(document.querySelector("[data-frame-band]")).toBeNull();
    expect(post.mock.calls.map(([message]) => message.type).filter((type) => type === "tabs" || type === "close-window")).toEqual([]);
  });
});
