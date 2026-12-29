import { describe, expect, it } from "vitest";
import { screen, waitFor, within } from "@testing-library/react";
import { signedIn, signedOut } from "~/test/fixtures";
import { methods } from "~/test/fixtures/public";
import { apiError, on, requests } from "~/test/network";
import { renderApp, renderUi } from "~/test/render";
import { ApiError } from "~/api/errors";
import { useApiMutation } from "./mutation";
import { notificationSettings } from "~/test/fixtures/notifications";

const PATH = "/settings/account/notifications";
const notifications = async () => within(await screen.findByRole("region", { name: "Notifications" }));

describe("a change that fails", () => {
  it("sends someone whose session ended to sign in and back", async () => {
    signedIn();
    on("GET", "me/notifications", notificationSettings());
    on("PUT", "me/notifications", () => {
      signedOut();
      on("GET", "auth/methods", methods());
      return apiError(401, "authentication", "Sign in to continue.");
    });
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("switch", { name: "Weekly summary" }));
    await waitFor(() => expect(window.location.pathname).toBe("/sign-in"));
    expect(new URLSearchParams(window.location.search).get("next")).toBe(PATH);
    expect(requests("PUT", "me/notifications")).toHaveLength(1);
  });

  it("says the console hit an unexpected error when the answer can't be read", async () => {
    signedIn();
    on("GET", "me/notifications", notificationSettings());
    on("PUT", "me/notifications", () => new Response("{", { status: 200, headers: { "content-type": "application/json" } }));
    const { user } = await renderApp(PATH);
    await user.click(await screen.findByRole("switch", { name: "Weekly summary" }));
    expect((await (await notifications()).findAllByText("The change wasn't made; reload the page and try again.")).length).toBeGreaterThan(0);
  });

  it("takes its error away once the same change goes through", async () => {
    signedIn();
    on("GET", "me/notifications", notificationSettings());
    let calls = 0;
    on("PUT", "me/notifications", () =>
      ++calls === 1
        ? apiError(503, "unavailable", "Kaeso can't reach its database right now; try again shortly.")
        : notificationSettings({ deliveries: { weekly_summary: "now" } }),
    );
    const { user } = await renderApp(PATH);
    const toggle = await screen.findByRole("switch", { name: "Weekly summary" });
    await user.click(toggle);
    const region = await notifications();
    expect((await region.findAllByText("Kaeso can't reach its database right now; try again shortly.")).length).toBeGreaterThan(0);
    await user.click(toggle);
    await waitFor(() => expect(calls).toBe(2));
    await waitFor(() => expect(region.queryByText("Kaeso can't reach its database right now; try again shortly.")).not.toBeInTheDocument());
  });

  it("shows one error, not one per attempt, when the same change keeps failing", async () => {
    signedIn();
    on("GET", "me/notifications", notificationSettings());
    on("PUT", "me/notifications", apiError(503, "unavailable", "Kaeso can't reach its database right now; try again shortly."));
    const { user } = await renderApp(PATH);
    const toggle = await screen.findByRole("switch", { name: "Weekly summary" });
    await user.click(toggle);
    const region = await notifications();
    await region.findAllByText("Kaeso can't reach its database right now; try again shortly.");
    await user.click(toggle);
    await waitFor(() => expect(requests("PUT", "me/notifications")).toHaveLength(2));
    await new Promise((r) => setTimeout(r, 300));
    const shown = region.getAllByText("Kaeso can't reach its database right now; try again shortly.").filter((el) => el.closest(".k-toast"));
    expect(shown).toHaveLength(1);
  });
});

it("says what went wrong also for a change that can't be written down, such as one that got a press for its input", async () => {
  function Save() {
    const save = useApiMutation<unknown, unknown>({
      mutationFn: () => Promise.reject(new ApiError({ type: "unavailable", status: 503, message: "Not now." })),
    });
    // As a press is, which knows the button, which knows the press.
    const press: { by?: unknown } = {};
    press.by = press;
    return <button onClick={() => save.mutate(press)}>Save</button>;
  }
  const { user } = await renderUi(<Save />);
  await user.click(screen.getByRole("button", { name: "Save" }));
  expect((await (await notifications()).findAllByText("Not now.")).length).toBeGreaterThan(0);
});
