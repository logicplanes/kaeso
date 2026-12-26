import { screen, waitFor } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { signedIn } from "~/test/fixtures";
import { apiKey, projectData, projectPath } from "~/test/fixtures/project";
import { renderApp } from "~/test/render";

afterEach(() => {
  vi.unstubAllGlobals();
  sessionStorage.clear();
});

it("writes down where the pages left last were scrolled when the page goes, and does without storage", async () => {
  signedIn();
  projectData({ keys: [apiKey()] });
  const { router } = await renderApp(projectPath("keys"));
  await screen.findByRole("gridcell", { name: /checkout-web/ });
  // The shell's listeners come after the page; before them nobody hears it go, nor that a page is left.
  await waitFor(() => {
    window.dispatchEvent(new Event("pagehide"));
    expect(sessionStorage.getItem("kaeso:places")).not.toBeNull();
  });
  const left = router.state.location.state.__TSR_key;
  const body = document.querySelector<HTMLElement>("main [data-frame-body]");
  if (!body) throw new Error("The page has no body to scroll.");
  body.scrollTop = 320;
  await router.navigate({ href: projectPath("limits") });
  await screen.findByRole("heading", { name: "Limits", level: 1 });
  window.dispatchEvent(new Event("pagehide"));
  expect(JSON.parse(sessionStorage.getItem("kaeso:places") ?? "[]")).toContainEqual([left, 320]);

  const refused = vi.fn(() => {
    throw new DOMException("full", "QuotaExceededError");
  });
  vi.stubGlobal("sessionStorage", { setItem: refused });
  expect(() => window.dispatchEvent(new Event("pagehide"))).not.toThrow();
  expect(refused).toHaveBeenCalled();
});

it("starts without places where the storage holds none it can read", async () => {
  sessionStorage.setItem("kaeso:places", "not json");
  vi.resetModules();
  await expect(import("./listeners")).resolves.toHaveProperty("default");
});
