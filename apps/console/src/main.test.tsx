import { afterEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, screen } from "@testing-library/react";
import type { Root } from "react-dom/client";
import { signedIn } from "~/test/fixtures";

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

// The tabs' code comes after the German texts, as it can over a network.
vi.mock("./shell/tabs/start", async (importOriginal) => {
  await import("virtual:kaeso-catalog/de");
  await import("./i18n/translated");
  await new Promise((resolve) => setTimeout(resolve, 50));
  return importOriginal();
});

afterEach(() => {
  act(() => roots.splice(0).forEach((root) => root.unmount()));
  cleanup();
  delete (window as { kaesoShell?: unknown }).kaesoShell;
  document.body.replaceChildren();
});

describe("the console at start in a window that draws its pages in tabs", () => {
  it("draws the page in German although the tabs' code arrives after the German texts", async () => {
    signedIn();
    localStorage.setItem("kaeso:locale", "de");
    window.history.replaceState(null, "", "/settings/account/profile");
    Object.assign(window, { kaesoShell: { platform: "macos", tabs: { saved: null }, post: () => {} } });
    const root = document.createElement("div");
    root.id = "root";
    // What index.html and boot.js leave for the first page in a small window; this start has to clear it away like a browser's.
    const shape = document.createElement("div");
    shape.id = "boot";
    document.body.append(root, shape);
    document.documentElement.dataset["boot"] = "list";
    await import("./main");
    expect(await screen.findByText("Ihr Name, Ihr Bild und Ihre E-Mail-Adresse, wie Ihre Kollegen sie sehen.", {}, { timeout: 10_000 })).toBeInTheDocument();
    expect(shape.isConnected).toBe(false);
    expect(document.documentElement).not.toHaveAttribute("data-boot");
  });
});
