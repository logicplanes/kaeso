import { act, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { signedIn } from "~/test/fixtures";
import { apiKey, projectData, projectMember, projectPath } from "~/test/fixtures/project";
import { requests } from "~/test/network";
import { asPhone } from "~/test/phone";
import { renderApp } from "~/test/render";

describe("the back gesture on a phone", () => {
  it("closes the menu on the page first, and leaves the page only when nothing lies on it", async () => {
    asPhone();
    signedIn();
    projectData({ keys: [apiKey()], members: [projectMember()] });
    const { user, router } = await renderApp(projectPath("limits"));
    await act(() => router.navigate({ href: projectPath("keys") }));
    await screen.findByRole("gridcell", { name: /checkout-web/ });

    await user.click(screen.getByRole("button", { name: "More actions" }));
    await screen.findByRole("menu");
    act(() => router.history.back());
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
    expect(router.state.location.pathname).toBe(projectPath("keys"));

    act(() => router.history.back());
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("limits")));
  });

  it("takes a sheet out of the address it stands in, and keeps the page before it", async () => {
    asPhone();
    signedIn();
    projectData({ keys: [apiKey()], members: [projectMember()] });
    const { user, router } = await renderApp(projectPath("limits"));
    await act(() => router.navigate({ href: projectPath("keys") }));
    await user.click(await screen.findByRole("gridcell", { name: /checkout-web/ }));
    await screen.findByRole("dialog");
    expect(router.state.location.search).toMatchObject({ key: "key_web" });

    act(() => router.history.back());
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    await waitFor(() => expect(window.location.pathname + window.location.search).toBe(projectPath("keys")));

    act(() => router.history.back());
    await waitFor(() => expect(window.location.pathname).toBe(projectPath("limits")));
  });

  it("closes the menu too where the console was opened on this very page, instead of leaving the console with it", async () => {
    asPhone();
    signedIn();
    projectData({ keys: [apiKey()], members: [projectMember()] });
    const { user, router } = await renderApp(projectPath("keys"));
    await screen.findByRole("gridcell", { name: /checkout-web/ });
    const asked = requests("GET").length;
    await user.click(screen.getByRole("button", { name: "More actions" }));
    await screen.findByRole("menu");
    const held = () => (window.history.state as { held?: boolean } | null)?.held;
    await waitFor(() => expect(held()).toBe(true));
    // The page behind the menu isn't loaded again for it.
    expect(requests("GET")).toHaveLength(asked);

    act(() => window.history.back());
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
    expect(router.state.location.pathname).toBe(projectPath("keys"));

    // The entry is held again for the next layer, and still after the page has written its address anew, twice.
    await waitFor(() => expect(held()).toBe(true));
    const entries = window.history.length;
    for (const search of ["?tab=archived", "?tab=active"]) {
      await act(() => router.navigate({ href: projectPath("keys") + search, replace: true }));
      await waitFor(() => expect(held()).toBe(true));
      expect(window.history).toHaveLength(entries);
    }

    // The next one leaves: it passes by the page's first entry, which would show the same page once more.
    await user.click(screen.getByRole("button", { name: "More actions" }));
    await screen.findByRole("menu");
    await waitFor(() => expect(held()).toBe(true));
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
    const left = vi.spyOn(window.history, "back");
    act(() => void window.dispatchEvent(new PopStateEvent("popstate", { state: {} })));
    expect(left).not.toHaveBeenCalled();
    act(() => window.history.back());
    await waitFor(() => expect(left).toHaveBeenCalledTimes(2));
  });
});
