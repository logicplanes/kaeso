import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, screen } from "@testing-library/react";
import { signedIn } from "~/test/fixtures";

// The tabs' code comes after the German texts, as it can over a network.
vi.mock("./shell/tabs/start", async (importOriginal) => {
  await import("virtual:kaeso-catalog/de");
  await import("./i18n/translated");
  await new Promise((resolve) => setTimeout(resolve, 50));
  return importOriginal();
});

afterEach(() => {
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
    document.body.append(root);
    await import("./main");
    expect(await screen.findByText("Ihr Name, Ihr Bild und Ihre E-Mail-Adresse, wie Ihre Kollegen sie sehen.", {}, { timeout: 10_000 })).toBeInTheDocument();
  });
});
