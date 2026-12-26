import { act, screen, waitFor } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { signedIn } from "~/test/fixtures";
import { sessionItem } from "~/test/fixtures/instance-account";
import { apiKey, projectData, projectMember, projectPath } from "~/test/fixtures/project";
import { on, requests } from "~/test/network";
import { asPhone, onScreen } from "~/test/phone";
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

  it("leaves the page in a small window with a mouse, as in every other one", async () => {
    onScreen({ width: 600 });
    signedIn();
    projectData({ keys: [apiKey()], members: [projectMember()] });
    const { user, router } = await renderApp(projectPath("limits"));
    await act(() => router.navigate({ href: projectPath("keys") }));
    await screen.findByRole("gridcell", { name: /checkout-web/ });
    await user.click(screen.getByRole("button", { name: "More actions" }));
    await screen.findByRole("menu");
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

  it("closes the menu there also where the page changes while the browser is on its way back to it", async () => {
    asPhone();
    signedIn();
    projectData({ keys: [apiKey()], members: [projectMember()] });
    const { user } = await renderApp(projectPath("keys"));
    await user.click(await screen.findByRole("button", { name: "More actions" }));
    await screen.findByRole("menu");
    await waitFor(() => expect((window.history.state as { held?: boolean } | null)?.held).toBe(true));
    const entries = window.history.length;

    // A browser takes the way forward a moment after it is asked to, and a new entry in between takes it away.
    const forward = window.history.forward.bind(window.history);
    vi.spyOn(window.history, "forward").mockImplementationOnce(() => {
      document.body.append(document.createElement("i"));
      setTimeout(forward, 20);
    });
    act(() => window.history.back());
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
    expect(window.history).toHaveLength(entries);
  });

  it("still leads back from the next page where that page came before the browser was back", async () => {
    asPhone();
    signedIn();
    projectData({ keys: [apiKey()], members: [projectMember()] });
    const { user, router } = await renderApp(projectPath("keys"));
    await user.click(await screen.findByRole("button", { name: "More actions" }));
    await screen.findByRole("menu");
    await waitFor(() => expect((window.history.state as { held?: boolean } | null)?.held).toBe(true));

    const forward = vi.spyOn(window.history, "forward").mockImplementationOnce(() => {});
    act(() => window.history.back());
    await waitFor(() => expect(forward).toHaveBeenCalled());
    await act(() => router.navigate({ href: projectPath("limits") }));
    expect(router.state.location.pathname).toBe(projectPath("limits"));
    act(() => window.history.back());
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("keys")));
  });
});

describe("the browser's Back on a computer", () => {
  it("closes the window on the page first, and asks when something was entered", async () => {
    signedIn();
    projectData({ keys: [apiKey()], members: [projectMember()] });
    const { user, router } = await renderApp(projectPath("limits"));
    await act(() => router.navigate({ href: projectPath("keys") }));
    await user.click(await screen.findByRole("button", { name: "Create key" }));
    const name = await screen.findByRole("textbox", { name: "Name" });
    await user.type(name, "ci");

    act(() => router.history.back());
    await user.click(await screen.findByRole("button", { name: "Go back" }));
    expect(name).toHaveValue("ci");

    act(() => router.history.back());
    await user.click(await screen.findByRole("button", { name: "Close without saving" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(router.state.location.pathname).toBe(projectPath("keys"));

    act(() => router.history.back());
    await waitFor(() => expect(router.state.location.pathname).toBe(projectPath("limits")));
  });

  it("answers a question with Cancel first, and never confirms it", async () => {
    signedIn();
    on("GET", "me/sessions", { data: [sessionItem(), sessionItem({ id: "ses_laptop", current: false })] });
    const { user, router } = await renderApp("/settings/account/appearance");
    await act(() => router.navigate({ href: "/settings/account/sessions" }));
    await user.click(await screen.findByRole("button", { name: "End session" }));
    await screen.findByRole("alertdialog", { name: "End this session?" });

    act(() => router.history.back());
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    expect(router.state.location.pathname).toBe("/settings/account/sessions");
    expect(requests("DELETE", "me/sessions/:session")).toHaveLength(0);

    act(() => router.history.back());
    await waitFor(() => expect(router.state.location.pathname).toBe("/settings/account/appearance"));
  });
});
