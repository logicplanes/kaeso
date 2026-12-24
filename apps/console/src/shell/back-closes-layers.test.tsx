import { act, screen, waitFor } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { signedIn } from "~/test/fixtures";
import { apiKey, projectData, projectMember, projectPath } from "~/test/fixtures/project";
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
});
